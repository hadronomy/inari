from __future__ import annotations

import asyncio
import json
import socket
import ssl
from collections.abc import Callable
from dataclasses import replace
from datetime import UTC, datetime, timedelta
from pathlib import Path
from typing import Any, cast

import httpx
import pytest
import zenoh
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, rsa
from cryptography.x509.oid import NameOID
from tests.factories import (
    certificate_enrollment as _certificate_enrollment,
    enrollment_record as _enrollment_record,
)
from inari.config import AgentSettings
from inari.core.exceptions import AgentError
from inari.core.version import API_VERSION, GATEWAY_PROTOCOL_VERSION
from inari.gateway.edge.caddy import CaddyControllerProfile
from inari.gateway.enrollment.auth import (
    UpstreamAuthProvider,
    ZitadelServiceAccountAuthProvider,
)
from inari.gateway.enrollment.service import (
    UPSTREAM_CERTIFICATE_BOOTSTRAP_TOKEN_KEY,
    UPSTREAM_ENROLLMENT_TOKEN_KEY,
    GatewayEnrollmentService,
)
from inari.gateway.models import (
    CertificateBootstrapAuthType,
    MutualTlsMode,
    UpstreamAuthMode,
    UpstreamCertificateMode,
    UpstreamDataPlaneKind,
    UpstreamEdgeProvider,
    resolve_mutual_tls_policy,
)
from inari.gateway.data_plane.zenoh import ZenohGatewayTransport
from inari.gateway.protocol import GatewaySnapshotPayload
from inari.security.certificates import CertificateLifecycleService
from inari.security.certificates.crypto import ManagedCertificateCryptoService
from inari.security.certificates.lifecycle import ManagedCertificateLifecycleManager
from inari.security.certificates.providers import (
    CertificateEnrollmentRequest,
    StepCaCertificateProvider,
    TrustBootstrapRequest,
)
from inari.security.identity import AgentIdentityService
from inari.security.models import GatewayMode
from inari.security.policies import SecurityPolicyService
from inari.security.secrets import MemorySecretStore
from inari.security.tls import TlsContextFactory


@pytest.mark.anyio
async def test_live_zenoh_sample_reaches_command_queue(tmp_path: Path) -> None:
    transport = ZenohGatewayTransport(
        settings=AgentSettings(),
        certificate_service=CertificateLifecycleService(
            certificate_path=tmp_path / "client.pem",
            private_key_path=tmp_path / "key.pem",
        ),
    )
    transport._loop = asyncio.get_running_loop()
    closed = asyncio.Event()
    with socket.socket() as address:
        address.bind(("127.0.0.1", 0))
        endpoint = f"tcp/127.0.0.1:{address.getsockname()[1]}"
    listener_config = zenoh.Config()
    listener_config.insert_json5("mode", '"peer"')
    listener_config.insert_json5("scouting/multicast/enabled", "false")
    listener_config.insert_json5("listen/endpoints", json.dumps([endpoint]))
    sender_config = zenoh.Config()
    sender_config.insert_json5("mode", '"client"')
    sender_config.insert_json5("scouting/multicast/enabled", "false")
    sender_config.insert_json5("connect/endpoints", json.dumps([endpoint]))
    key = "inari/test/live-command"
    with zenoh.open(listener_config) as listener:
        subscriber = listener.declare_subscriber(
            key,
            lambda sample: transport._handle_live_command_sample(sample, closed=closed),
        )
        try:
            with zenoh.open(sender_config) as sender:
                await asyncio.sleep(0.2)
                sender.put(
                    key,
                    json.dumps(
                        {
                            "type": "controller.command.execute_device_command",
                            "message_id": "message-1",
                            "command_id": "command-1",
                            "sequence": 1,
                            "payload": {
                                "target": {"device_id": "device-1"},
                                "command": {"kind": "print_test_page"},
                            },
                        }
                    ),
                )
                command = await asyncio.wait_for(
                    transport._command_queue.get(), timeout=2
                )
        finally:
            subscriber.undeclare()
    assert command.command_id == "command-1"
    assert command.sequence == 1
    assert transport._command_queue.empty()


@pytest.mark.anyio
@pytest.mark.parametrize("replace_invitation", [False, True])
async def test_enrollment_serializes_requests_and_preserves_a_newer_invitation(
    tmp_path: Path, replace_invitation: bool
) -> None:
    entered = asyncio.Event()
    release = asyncio.Event()
    requests: list[str] = []
    secrets = MemorySecretStore()
    secrets.set_secret(UPSTREAM_ENROLLMENT_TOKEN_KEY, "first-invitation")

    async def handler(request: httpx.Request) -> httpx.Response:
        requests.append(request.headers["Authorization"])
        entered.set()
        await release.wait()
        return httpx.Response(200, json=_enrollment_response_payload())

    settings = AgentSettings(
        gateway_mode=GatewayMode.MANAGED,
        upstream_base_url="https://controller.example.com",
        upstream_certificate_mode=UpstreamCertificateMode.NONE,
    )
    service = GatewayEnrollmentService(
        settings=settings,
        identity_service=AgentIdentityService(identity_path=tmp_path / "identity.pem"),
        secret_store=secrets,
        tls_context_factory=TlsContextFactory(settings),
        certificate_service=CertificateLifecycleService(
            certificate_path=tmp_path / "client.pem",
            private_key_path=tmp_path / "identity.pem",
        ),
        auth_provider=cast(UpstreamAuthProvider, StaticAuthProvider({})),
        metadata_path=tmp_path / "enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=lambda **kwargs: httpx.AsyncClient(
            transport=httpx.MockTransport(handler), **kwargs
        ),
    )
    first = asyncio.create_task(service.ensure_enrolled())
    await asyncio.wait_for(entered.wait(), timeout=2)
    if replace_invitation:
        secrets.set_secret(UPSTREAM_ENROLLMENT_TOKEN_KEY, "second-invitation")
        release.set()
        with pytest.raises(AgentError) as error:
            await first
        assert error.value.code == "ENROLLMENT_SUPERSEDED"
        assert secrets.get_secret(UPSTREAM_ENROLLMENT_TOKEN_KEY) == "second-invitation"
        assert not service.metadata_path.exists()
        assert await service.ensure_enrolled() is not None
        assert requests == ["Bearer first-invitation", "Bearer second-invitation"]
    else:
        second = asyncio.create_task(service.ensure_enrolled())
        release.set()
        records = await asyncio.gather(first, second)
        assert records[0] == records[1]
        assert requests == ["Bearer first-invitation"]


def test_controller_https_excludes_managed_credentials_and_uses_explicit_ca(
    tmp_path: Path, monkeypatch
) -> None:
    key = ec.generate_private_key(ec.SECP256R1())
    ca = _issue_certificate(
        subject_name="Explicit Controller CA",
        issuer_name="Explicit Controller CA",
        subject_key=key.public_key(),
        issuer_key=key,
        not_valid_after=datetime.now(UTC) + timedelta(days=1),
        is_ca=True,
    )
    controller_ca = tmp_path / "controller-ca.pem"
    controller_ca.write_bytes(ca.public_bytes(serialization.Encoding.PEM))
    (tmp_path / "upstream-ca.pem").write_text("rejected managed root")
    (tmp_path / "upstream-client-cert.pem").write_text("rejected client certificate")

    def reject_client_credentials(*args, **kwargs):
        pytest.fail("Controller HTTPS loaded managed client credentials")

    monkeypatch.setattr(ssl.SSLContext, "load_cert_chain", reject_client_credentials)
    context = TlsContextFactory(
        AgentSettings(security_state_dir=tmp_path, tls_ca_path=controller_ca)
    ).create_controller_context()
    assert ca.public_bytes(serialization.Encoding.DER) in context.get_ca_certs(
        binary_form=True
    )
    assert context.verify_mode == ssl.CERT_REQUIRED
    assert context.check_hostname


@pytest.mark.anyio
async def test_closing_zenoh_session_wakes_listener_and_discards_old_commands(
    tmp_path: Path,
) -> None:
    transport = ZenohGatewayTransport(
        settings=AgentSettings(),
        certificate_service=CertificateLifecycleService(
            certificate_path=tmp_path / "client.pem",
            private_key_path=tmp_path / "key.pem",
        ),
    )
    closed = asyncio.Event()
    transport._session_closed = closed
    listener = asyncio.create_task(transport._next_command(closed))
    await asyncio.sleep(0)
    await transport.close()
    assert await asyncio.wait_for(listener, timeout=2) is None
    transport._command_queue.put_nowait(object())
    await transport.close()
    assert transport._command_queue.empty()


def test_zenoh_uses_managed_root_and_reopens_after_certificate_renewal(
    tmp_path: Path,
) -> None:
    key = ec.generate_private_key(ec.SECP256R1())
    ca = _issue_certificate(
        subject_name="Managed CA",
        issuer_name="Managed CA",
        subject_key=key.public_key(),
        issuer_key=key,
        not_valid_after=datetime.now(UTC) + timedelta(days=1),
        is_ca=True,
    )
    identity = AgentIdentityService(identity_path=tmp_path / "identity.pem")
    csr = x509.load_pem_x509_csr(identity.build_csr_pem().encode())
    store = CertificateLifecycleService(
        certificate_path=tmp_path / "client.pem",
        private_key_path=identity.identity_path,
        ca_path=tmp_path / "managed-root.pem",
    )
    store.install_certificate_authority(
        ca.public_bytes(serialization.Encoding.PEM).decode()
    )
    store.install(
        certificate_pem=_issue_certificate_from_csr(csr, key, issuer_name="Managed CA")
        .public_bytes(serialization.Encoding.PEM)
        .decode()
    )
    transport = ZenohGatewayTransport(
        settings=AgentSettings(
            upstream_trust_client_ca=False, tls_ca_path=tmp_path / "controller-root.pem"
        ),
        certificate_service=store,
    )
    record = replace(
        _enrollment_record(), certificate_mode=UpstreamCertificateMode.STEP_CA
    )
    config = transport._build_config(record)
    assert json.loads(config.get_json("transport/link/tls/root_ca_certificate")) == str(
        store.ca_path
    )
    before = transport._session_fingerprint(record)
    store.install(
        certificate_pem=_issue_certificate_from_csr(csr, key, issuer_name="Managed CA")
        .public_bytes(serialization.Encoding.PEM)
        .decode()
    )
    assert transport._session_fingerprint(record) != before


@pytest.mark.anyio
async def test_zitadel_auth_provider_exchanges_and_caches_token(tmp_path: Path) -> None:
    key_path = tmp_path / "zitadel-service-account.json"
    rsa_key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    key_path.write_text(
        json.dumps(
            {
                "keyId": "sa-key-1",
                "userId": "service-user-1",
                "key": rsa_key.private_bytes(
                    serialization.Encoding.PEM,
                    serialization.PrivateFormat.PKCS8,
                    serialization.NoEncryption(),
                ).decode("utf-8"),
            }
        ),
        encoding="utf-8",
    )
    fake_client = FakeAsyncHttpClient(
        response_payload={
            "access_token": "zitadel-token",
            "token_type": "Bearer",
            "expires_in": 300,
        }
    )
    provider = ZitadelServiceAccountAuthProvider(
        settings=AgentSettings(
            upstream_auth_mode=UpstreamAuthMode.ZITADEL_SERVICE_ACCOUNT,
            zitadel_base_url="https://zitadel.example.com",
            zitadel_service_account_key_path=key_path,
            zitadel_requested_scopes=["openid", "events:read"],
        ),
        http_client_factory=_http_client_factory(fake_client),
    )

    first = await provider.headers_for_enrollment()
    assert first["Authorization"] == "Bearer zitadel-token"
    assert fake_client.post_calls == 1
    assert (
        fake_client.last_post_data["grant_type"]
        == "urn:ietf:params:oauth:grant-type:jwt-bearer"
    )
    assert "openid" in fake_client.last_post_data["scope"]


@pytest.mark.anyio
@pytest.mark.parametrize("installed_certificate", [False, True])
async def test_enrollment_can_be_authorized_by_provider_without_controller_token(
    tmp_path: Path,
    installed_certificate: bool,
) -> None:
    certificate_path = tmp_path / "upstream-client-cert.pem"
    if installed_certificate:
        fixture = (
            Path(__file__).resolve().parents[3]
            / "crates/controller-domain/tests/fixtures/enrollment/wrong-san.cert.pem"
        )
        certificate_path.write_bytes(fixture.read_bytes())
    identity_service = AgentIdentityService(
        identity_path=tmp_path / "identity.pem", certificate_path=certificate_path
    )
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=tmp_path / "identity.pem",
        ca_path=tmp_path / "upstream-ca.pem",
    )
    http_client = FakeAsyncHttpClient(
        response_payload=_enrollment_response_payload(
            controller_actions=("jobs:cancel",),
            certificate={
                "mode": "step_ca",
                "enrollment": {
                    "base_url": "https://step-ca.example.com",
                    "trust": {"root_fingerprint": "0123abcd"},
                    "bootstrap_auth": {
                        "type": "ott",
                        "token": "ott_bootstrap_token",
                    },
                },
            },
        )
    )
    service = GatewayEnrollmentService(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_auth_mode=UpstreamAuthMode.ZITADEL_SERVICE_ACCOUNT,
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
        ),
        identity_service=identity_service,
        secret_store=MemorySecretStore(),
        tls_context_factory=TlsContextFactory(AgentSettings()),
        certificate_service=certificate_service,
        auth_provider=cast(
            UpstreamAuthProvider,
            StaticAuthProvider({"Authorization": "Bearer zitadel-token"}),
        ),
        metadata_path=tmp_path / "upstream-enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=_http_client_factory(http_client),
    )

    record = await service.ensure_enrolled()

    assert "certificate_pem" not in http_client.last_post_json
    assert record is not None
    assert record.data_plane.kind is UpstreamDataPlaneKind.ZENOH
    assert record.data_plane.namespace == "iot/v1/agents/agt_test"
    assert http_client.last_post_headers["Authorization"] == "Bearer zitadel-token"
    state_jwk = http_client.last_post_json["state_signing_jwk"]
    assert state_jwk == service.state_signing_keys.public_jwk()
    assert state_jwk["x"] != identity_service.get_or_create_identity().public_jwk["x"]
    assert "d" not in state_jwk
    assert service.load_enrollment() == record


@pytest.mark.anyio
async def test_enrollment_uses_bearer_enrollment_token_and_persists_step_ca_bootstrap_without_metadata_ott(
    tmp_path: Path,
) -> None:
    identity_service = AgentIdentityService(identity_path=tmp_path / "identity.pem")
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=tmp_path / "identity.pem",
        ca_path=tmp_path / "upstream-ca.pem",
    )
    secret_store = MemorySecretStore()
    http_client = FakeAsyncHttpClient(
        response_payload=_enrollment_response_payload(
            controller_actions=("jobs:cancel",),
            certificate={
                "mode": "step_ca",
                "enrollment": {
                    "base_url": "https://step-ca.example.com",
                    "trust": {"root_fingerprint": "0123abcd"},
                    "bootstrap_auth": {
                        "type": "ott",
                        "token": "ott_bootstrap_token",
                    },
                    "subject": "agt_test",
                    "authorized_sans": ["urn:inari:agt_test"],
                    "requires_mutual_tls_after_issuance": True,
                },
            },
        )
    )
    service = GatewayEnrollmentService(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            upstream_enrollment_token="bootstrap-token",
        ),
        identity_service=identity_service,
        secret_store=secret_store,
        tls_context_factory=TlsContextFactory(AgentSettings()),
        certificate_service=certificate_service,
        auth_provider=cast(UpstreamAuthProvider, StaticAuthProvider({})),
        metadata_path=tmp_path / "upstream-enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=_http_client_factory(http_client),
    )

    record = await service.ensure_enrolled()

    assert record is not None
    assert http_client.last_post_headers["Authorization"] == "Bearer bootstrap-token"
    assert "enrollment_code" not in http_client.last_post_json
    assert http_client.last_post_json["dispatch_key"]["kem"] == (
        "dhkem_x25519_hkdf_sha256"
    )
    assert http_client.last_post_json["dispatch_key"]["key_id"].startswith("dispatch_")
    assert record.certificate_enrollment is not None
    assert record.certificate_enrollment.bootstrap_auth is not None
    assert (
        record.certificate_enrollment.bootstrap_auth.type
        is CertificateBootstrapAuthType.OTT
    )
    assert record.certificate_enrollment.bootstrap_auth.token == "ott_bootstrap_token"
    assert (
        secret_store.get_secret(UPSTREAM_CERTIFICATE_BOOTSTRAP_TOKEN_KEY)
        == "ott_bootstrap_token"
    )
    metadata = json.loads(
        (tmp_path / "upstream-enrollment.json").read_text(encoding="utf-8")
    )
    assert "certificate_enrollment" in metadata
    assert metadata["dispatch_key_id"].startswith("dispatch_")
    assert "token" not in metadata["certificate_enrollment"]["bootstrap_auth"]

    reloaded = service.load_enrollment()
    assert reloaded is not None
    assert reloaded.certificate_enrollment is not None
    assert reloaded.certificate_enrollment.bootstrap_auth is not None
    assert reloaded.certificate_enrollment.bootstrap_auth.token == "ott_bootstrap_token"


@pytest.mark.anyio
async def test_enrollment_rejects_unsupported_selected_protocol_version(
    tmp_path: Path,
) -> None:
    identity_service = AgentIdentityService(identity_path=tmp_path / "identity.pem")
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=tmp_path / "identity.pem",
        ca_path=tmp_path / "upstream-ca.pem",
    )
    payload = _enrollment_response_payload(certificate=None)
    payload["selected_protocol_version"] = "1900-01-01"
    service = GatewayEnrollmentService(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.NONE,
            upstream_enrollment_token="bootstrap-token",
        ),
        identity_service=identity_service,
        secret_store=MemorySecretStore(),
        tls_context_factory=TlsContextFactory(AgentSettings()),
        certificate_service=certificate_service,
        auth_provider=cast(UpstreamAuthProvider, StaticAuthProvider({})),
        metadata_path=tmp_path / "upstream-enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=_http_client_factory(FakeAsyncHttpClient(payload)),
    )

    with pytest.raises(AgentError, match="unsupported gateway protocol version"):
        await service.ensure_enrolled()

    assert not (tmp_path / "upstream-enrollment.json").exists()


@pytest.mark.anyio
async def test_enrollment_persists_exact_managed_dispatch_trust(tmp_path: Path) -> None:
    identity_service = AgentIdentityService(identity_path=tmp_path / "identity.pem")
    agent_id = identity_service.get_or_create_identity().agent_id
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=tmp_path / "identity.pem",
        ca_path=tmp_path / "upstream-ca.pem",
    )
    payload = _enrollment_response_payload(
        controller_actions=("managed_work:dispatch",),
        certificate=None,
        managed_dispatch={
            "scope": {
                "organization_id": "org_test",
                "site_id": "site_test",
                "agent_id": agent_id,
            },
            "issuer": "controller-1",
            "epoch": 7,
            "verification_jwk": {
                "kty": "OKP",
                "crv": "Ed25519",
                "x": "a" * 43,
                "kid": "dispatch-key-1",
                "alg": "EdDSA",
                "use": "sig",
            },
        },
    )
    service = GatewayEnrollmentService(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.NONE,
            upstream_enrollment_token="bootstrap-token",
        ),
        identity_service=identity_service,
        secret_store=MemorySecretStore(),
        tls_context_factory=TlsContextFactory(AgentSettings()),
        certificate_service=certificate_service,
        auth_provider=cast(UpstreamAuthProvider, StaticAuthProvider({})),
        metadata_path=tmp_path / "upstream-enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=_http_client_factory(FakeAsyncHttpClient(payload)),
    )

    record = await service.ensure_enrolled()

    assert record is not None
    assert record.managed_dispatch is not None
    assert record.managed_dispatch.scope.organization_id == "org_test"
    assert record.managed_dispatch.scope.agent_id == agent_id
    assert record.managed_dispatch.epoch == 7
    assert record.managed_dispatch.verification_jwk.kid == "dispatch-key-1"
    reloaded = service.load_enrollment()
    assert reloaded is not None
    assert reloaded.managed_dispatch == record.managed_dispatch


@pytest.mark.anyio
async def test_step_ca_bootstrap_defaults_to_requiring_mtls_after_issuance(
    tmp_path: Path,
) -> None:
    identity_service = AgentIdentityService(identity_path=tmp_path / "identity.pem")
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=tmp_path / "identity.pem",
        ca_path=tmp_path / "upstream-ca.pem",
    )
    service = GatewayEnrollmentService(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            upstream_enrollment_token="bootstrap-token",
        ),
        identity_service=identity_service,
        secret_store=MemorySecretStore(),
        tls_context_factory=TlsContextFactory(AgentSettings()),
        certificate_service=certificate_service,
        auth_provider=cast(UpstreamAuthProvider, StaticAuthProvider({})),
        metadata_path=tmp_path / "upstream-enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=_http_client_factory(
            FakeAsyncHttpClient(
                response_payload=_enrollment_response_payload(
                    controller_actions=("jobs:cancel",),
                    certificate={
                        "mode": "step_ca",
                        "enrollment": {
                            "base_url": "https://step-ca.example.com",
                            "trust": {"root_fingerprint": "0123abcd"},
                            "bootstrap_auth": {
                                "type": "ott",
                                "token": "ott_bootstrap_token",
                            },
                        },
                    },
                )
            )
        ),
    )

    record = await service.ensure_enrolled()

    assert record is not None
    assert record.certificate_enrollment is not None
    assert record.certificate_enrollment.requires_mutual_tls_after_issuance is True


@pytest.mark.anyio
@pytest.mark.parametrize(
    "stored_protocol", [None, "2026-09-06", GATEWAY_PROTOCOL_VERSION]
)
async def test_managed_certificate_lifecycle_bootstraps_issues_and_clears_ott(
    tmp_path: Path,
    stored_protocol: str | None,
) -> None:
    ca_key = ec.generate_private_key(ec.SECP256R1())
    ca_cert = _issue_certificate(
        subject_name="Example Step CA",
        issuer_name="Example Step CA",
        subject_key=ca_key.public_key(),
        issuer_key=ca_key,
        not_valid_after=datetime.now(tz=UTC) + timedelta(days=365),
        is_ca=True,
    )
    ca_pem = ca_cert.public_bytes(serialization.Encoding.PEM).decode("utf-8")
    identity_service = AgentIdentityService(identity_path=tmp_path / "identity.pem")
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=tmp_path / "identity.pem",
        ca_path=tmp_path / "upstream-ca.pem",
    )
    secret_store = MemorySecretStore()
    http_client = FakeAsyncHttpClient(
        response_payload=_enrollment_response_payload(
            controller_actions=("jobs:cancel",),
            certificate={
                "mode": "step_ca",
                "enrollment": {
                    "base_url": "https://step-ca.example.com",
                    "trust": {"root_fingerprint": _fingerprint(ca_cert)},
                    "bootstrap_auth": {
                        "type": "ott",
                        "token": "ott_bootstrap_token",
                    },
                },
            },
        )
    )
    provider = StepCaCertificateProvider(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            upstream_enrollment_token="bootstrap-token",
            step_ca_url="https://step-ca.example.com",
            step_ca_root_fingerprint=_fingerprint(ca_cert),
        ),
        certificate_service=certificate_service,
        http_client_factory=_http_client_factory(
            StepCaHttpClient(
                root_pem=ca_pem,
                ca_key=ca_key,
                certificate_service=certificate_service,
            )
        ),
    )
    enrollment_service = GatewayEnrollmentService(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            upstream_enrollment_token="bootstrap-token",
        ),
        identity_service=identity_service,
        secret_store=secret_store,
        tls_context_factory=TlsContextFactory(AgentSettings()),
        certificate_service=certificate_service,
        auth_provider=cast(UpstreamAuthProvider, StaticAuthProvider({})),
        metadata_path=tmp_path / "upstream-enrollment.json",
        snapshot_provider=_gateway_snapshot_payload,
        http_client_factory=_http_client_factory(http_client),
    )
    lifecycle = ManagedCertificateLifecycleManager(
        settings=AgentSettings(
            gateway_mode=GatewayMode.MANAGED,
            upstream_base_url="https://controller.example.com",
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            step_ca_url="https://step-ca.example.com",
            step_ca_root_fingerprint=_fingerprint(ca_cert),
        ),
        enrollment_service=enrollment_service,
        certificate_service=certificate_service,
        certificate_provider=provider,
        certificate_crypto_service=ManagedCertificateCryptoService(
            identity_service=identity_service
        ),
    )

    identity = identity_service.get_or_create_identity()
    original_key = identity_service.identity_path.read_bytes()
    initial = await enrollment_service.ensure_enrolled()
    assert initial is not None
    assert await lifecycle.ensure_current(trigger="initial") is not None
    old_csr = x509.load_pem_x509_csr(
        identity_service.build_csr_pem(uri_sans=("urn:old:configured-san",)).encode()
    )
    old_certificate = _issue_certificate_from_csr(old_csr, ca_key)
    certificate_service.install(
        certificate_pem=old_certificate.public_bytes(
            serialization.Encoding.PEM
        ).decode()
    )
    metadata = json.loads(enrollment_service.metadata_path.read_text())
    if stored_protocol is None:
        metadata.pop("protocol_version")
    else:
        metadata["protocol_version"] = stored_protocol
    enrollment_service.metadata_path.write_text(json.dumps(metadata))
    if stored_protocol == GATEWAY_PROTOCOL_VERSION:
        assert enrollment_service.load_enrollment() is not None
    else:
        assert enrollment_service.load_enrollment() is None
    secret_store.set_secret(UPSTREAM_ENROLLMENT_TOKEN_KEY, "fresh-invitation")

    assert enrollment_service.load_enrollment() is None
    renewed = await enrollment_service.ensure_enrolled()
    assert renewed is not None
    assert http_client.post_calls == 2
    assert http_client.last_post_headers["Authorization"] == "Bearer fresh-invitation"
    assert http_client.last_post_json["agent_id"] == identity.agent_id
    certificate = await lifecycle.ensure_current(enrollment=renewed, trigger="test")

    assert identity_service.identity_path.read_bytes() == original_key
    assert certificate is not None
    issued = x509.load_pem_x509_certificate(certificate.certificate_path.read_bytes())
    assert list(
        issued.extensions.get_extension_for_class(x509.SubjectAlternativeName).value
    ) == [
        x509.UniformResourceIdentifier(
            identity_service.default_uri_san(identity.agent_id)
        )
    ]
    assert lifecycle.current_status().state.value == "valid"
    reloaded = enrollment_service.load_enrollment()
    assert reloaded is not None
    assert reloaded.certificate_enrollment is not None
    assert reloaded.certificate_enrollment.bootstrap_auth is not None
    assert reloaded.certificate_enrollment.bootstrap_auth.token is None


@pytest.mark.anyio
async def test_step_ca_provider_bootstraps_root_and_issues_certificate(
    tmp_path: Path,
) -> None:
    ca_key = ec.generate_private_key(ec.SECP256R1())
    ca_cert = _issue_certificate(
        subject_name="Example Step CA",
        issuer_name="Example Step CA",
        subject_key=ca_key.public_key(),
        issuer_key=ca_key,
        not_valid_after=datetime.now(tz=UTC) + timedelta(days=365),
        is_ca=True,
    )
    ca_pem = ca_cert.public_bytes(serialization.Encoding.PEM).decode("utf-8")
    identity_path = tmp_path / "identity.pem"
    identity_service = AgentIdentityService(identity_path=identity_path)
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=identity_path,
        ca_path=tmp_path / "upstream-ca.pem",
    )
    sign_client = StepCaHttpClient(
        root_pem=ca_pem,
        ca_key=ca_key,
        certificate_service=certificate_service,
    )
    provider = StepCaCertificateProvider(
        settings=AgentSettings(
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            step_ca_url="https://step-ca.example.com",
            step_ca_root_fingerprint=_fingerprint(ca_cert),
        ),
        certificate_service=certificate_service,
        http_client_factory=_http_client_factory(sign_client),
    )
    enrollment = _enrollment_record(
        certificate_enrollment=_certificate_enrollment(
            root_fingerprint=_fingerprint(ca_cert),
            token="ott_bootstrap_token",
            subject=identity_service.get_or_create_identity().agent_id,
            authorized_sans=(
                identity_service.default_uri_san(
                    identity_service.get_or_create_identity().agent_id
                ),
            ),
        )
    )

    assert enrollment.certificate_enrollment is not None
    await provider.bootstrap_trust(
        TrustBootstrapRequest(enrollment=enrollment.certificate_enrollment)
    )
    request = ManagedCertificateCryptoService(
        identity_service=identity_service
    ).build_request(enrollment.certificate_enrollment)
    material = await provider.enroll(
        CertificateEnrollmentRequest(
            enrollment=enrollment.certificate_enrollment,
            csr_pem=request.csr_pem,
        )
    )

    assert material is not None
    installed = certificate_service.install(
        certificate_pem=material.certificate_chain_pem,
    )
    assert installed is not None
    assert (tmp_path / "upstream-ca.pem").exists()
    assert (tmp_path / "upstream-client-cert.pem").exists()
    assert sign_client.sign_calls == 1


@pytest.mark.anyio
async def test_step_ca_provider_replaces_rotated_root_certificate(
    tmp_path: Path,
) -> None:
    old_ca_key = ec.generate_private_key(ec.SECP256R1())
    old_ca_cert = _issue_certificate(
        subject_name="Old Step CA",
        issuer_name="Old Step CA",
        subject_key=old_ca_key.public_key(),
        issuer_key=old_ca_key,
        not_valid_after=datetime.now(tz=UTC) + timedelta(days=365),
        is_ca=True,
    )
    new_ca_key = ec.generate_private_key(ec.SECP256R1())
    new_ca_cert = _issue_certificate(
        subject_name="New Step CA",
        issuer_name="New Step CA",
        subject_key=new_ca_key.public_key(),
        issuer_key=new_ca_key,
        not_valid_after=datetime.now(tz=UTC) + timedelta(days=365),
        is_ca=True,
    )
    identity_path = tmp_path / "identity.pem"
    certificate_service = CertificateLifecycleService(
        certificate_path=tmp_path / "upstream-client-cert.pem",
        private_key_path=identity_path,
        ca_path=tmp_path / "upstream-ca.pem",
    )
    certificate_service.install_certificate_authority(
        old_ca_cert.public_bytes(serialization.Encoding.PEM).decode("utf-8")
    )
    provider = StepCaCertificateProvider(
        settings=AgentSettings(
            upstream_certificate_mode=UpstreamCertificateMode.STEP_CA,
            step_ca_url="https://step-ca.example.com",
            step_ca_root_fingerprint=_fingerprint(new_ca_cert),
        ),
        certificate_service=certificate_service,
        http_client_factory=_http_client_factory(
            StepCaHttpClient(
                root_pem=new_ca_cert.public_bytes(serialization.Encoding.PEM).decode(
                    "utf-8"
                ),
                ca_key=new_ca_key,
                certificate_service=certificate_service,
            )
        ),
    )
    enrollment = _enrollment_record(
        certificate_enrollment=_certificate_enrollment(
            root_fingerprint=_fingerprint(new_ca_cert),
            token="ott_bootstrap_token",
        )
    )

    assert enrollment.certificate_enrollment is not None
    await provider.bootstrap_trust(
        TrustBootstrapRequest(enrollment=enrollment.certificate_enrollment)
    )
    request = ManagedCertificateCryptoService(
        identity_service=AgentIdentityService(identity_path=identity_path)
    ).build_request(enrollment.certificate_enrollment)
    material = await provider.enroll(
        CertificateEnrollmentRequest(
            enrollment=enrollment.certificate_enrollment,
            csr_pem=request.csr_pem,
        )
    )

    assert material is not None
    installed = certificate_service.install(
        certificate_pem=material.certificate_chain_pem,
    )
    assert installed is not None
    assert certificate_service.ca_path is not None
    installed_ca_pem = certificate_service.ca_path.read_text(encoding="utf-8")
    assert _fingerprint(
        x509.load_pem_x509_certificate(installed_ca_pem.encode("utf-8"))
    ) == _fingerprint(new_ca_cert)


def test_caddy_required_mtls_requires_enrollment_route_or_existing_certificate(
    tmp_path: Path,
) -> None:
    settings = AgentSettings(
        gateway_mode=GatewayMode.MANAGED,
        upstream_base_url="https://controller.example.com",
        upstream_edge_provider=UpstreamEdgeProvider.CADDY,
        upstream_mutual_tls_mode=MutualTlsMode.REQUIRED,
        security_state_dir=tmp_path,
    )

    with pytest.raises(RuntimeError):
        SecurityPolicyService(settings).validate_startup()


def test_zitadel_requires_key_material() -> None:
    settings = AgentSettings(
        gateway_mode=GatewayMode.MANAGED,
        upstream_base_url="https://controller.example.com",
        upstream_auth_mode=UpstreamAuthMode.ZITADEL_SERVICE_ACCOUNT,
        zitadel_base_url="https://zitadel.example.com",
    )

    with pytest.raises(RuntimeError):
        SecurityPolicyService(settings).validate_startup()


def test_managed_gateway_requires_certificate_mode_for_zenoh() -> None:
    settings = AgentSettings(
        gateway_mode=GatewayMode.MANAGED,
        upstream_base_url="https://controller.example.com",
        upstream_certificate_mode=UpstreamCertificateMode.NONE,
    )

    with pytest.raises(RuntimeError):
        SecurityPolicyService(settings).validate_startup()


def test_caddy_profile_renders_required_client_auth_snippet() -> None:
    profile = CaddyControllerProfile.from_settings(
        AgentSettings(
            upstream_edge_provider=UpstreamEdgeProvider.CADDY,
            upstream_mutual_tls_mode=MutualTlsMode.REQUIRED,
        )
    )

    rendered = profile.render_example()

    assert "client_auth" in rendered
    assert "require_and_verify" in rendered


def test_optional_mutual_tls_promotes_to_required_after_certificate_issuance() -> None:
    policy = resolve_mutual_tls_policy(
        MutualTlsMode.OPTIONAL,
        certificate_mode=UpstreamCertificateMode.STEP_CA,
        client_certificate_present=True,
        certificate_enrollment=_certificate_enrollment(
            base_url="https://ca.example.com",
            root_fingerprint="0123abcd",
        ),
    )

    assert policy.effective_mode is MutualTlsMode.REQUIRED
    assert policy.requires_client_certificate is True


def test_optional_mutual_tls_respects_explicit_post_issuance_opt_out() -> None:
    policy = resolve_mutual_tls_policy(
        MutualTlsMode.OPTIONAL,
        certificate_mode=UpstreamCertificateMode.STEP_CA,
        client_certificate_present=True,
        certificate_enrollment=_certificate_enrollment(
            base_url="https://ca.example.com",
            root_fingerprint="0123abcd",
            requires_mutual_tls_after_issuance=False,
        ),
    )

    assert policy.effective_mode is MutualTlsMode.OPTIONAL
    assert policy.requires_client_certificate is False


class StaticAuthProvider:
    mode = "static"

    def __init__(self, headers: dict[str, str]) -> None:
        self.headers = headers

    async def headers_for_enrollment(self) -> dict[str, str]:
        return dict(self.headers)

    async def invalidate(self) -> None:
        return None


class FakeAsyncHttpClient:
    def __init__(self, response_payload: dict[str, object]) -> None:
        self.response_payload = response_payload
        self.post_calls = 0
        self.last_post_headers: dict[str, str] = {}
        self.last_post_data: dict[str, str] = {}
        self.last_post_json: dict[str, Any] = {}

    async def __aenter__(self):
        return self

    async def __aexit__(self, exc_type, exc, tb) -> None:
        return None

    async def post(
        self,
        url: str,
        *,
        data: dict[str, str] | None = None,
        json: dict[str, Any] | None = None,
        headers=None,
    ):
        self.post_calls += 1
        self.last_post_headers = dict(headers or {})
        if data is not None:
            self.last_post_data = dict(data)
        self.last_post_json = dict(json or {})
        return FakeAsyncResponse(self.response_payload)


class StepCaHttpClient:
    def __init__(
        self,
        *,
        root_pem: str,
        ca_key,
        certificate_service: CertificateLifecycleService,
    ) -> None:
        self.root_pem = root_pem
        self.ca_key = ca_key
        self.certificate_service = certificate_service
        self.sign_calls = 0

    async def __aenter__(self):
        return self

    async def __aexit__(self, exc_type, exc, tb) -> None:
        return None

    async def get(self, url: str):
        return FakeTextResponse(self.root_pem)

    async def post(self, url: str, *, json: dict[str, str] | None = None, headers=None):
        if url.endswith("/sign"):
            self.sign_calls += 1
            assert json is not None
            csr = x509.load_pem_x509_csr(json["csr"].encode("utf-8"))
            certificate = _issue_certificate_from_csr(
                csr,
                self.ca_key,
                issuer_name=_certificate_common_name(self.root_pem),
            )
            return FakeAsyncResponse(
                {
                    "crt": certificate.public_bytes(serialization.Encoding.PEM).decode(
                        "utf-8"
                    ),
                    "ca": self.root_pem,
                }
            )
        certificate_path, _, _ = self.certificate_service.current_cert_chain()
        current_cert = (
            Path(certificate_path).read_text(encoding="utf-8")
            if certificate_path
            else self.root_pem
        )
        return FakeAsyncResponse({"crt": current_cert, "ca": self.root_pem})


class FakeAsyncResponse:
    def __init__(self, payload: dict[str, object]) -> None:
        self.payload = payload
        self.status_code = 200
        self.content = json.dumps(payload).encode("utf-8") if payload else b""
        self.text = json.dumps(payload)

    def raise_for_status(self) -> None:
        return None

    def json(self) -> dict[str, object]:
        return dict(self.payload)


class FakeTextResponse:
    def __init__(self, text: str) -> None:
        self.text = text
        self.status_code = 200
        self.content = text.encode("utf-8")

    def raise_for_status(self) -> None:
        return None

    def json(self) -> dict[str, str]:
        return {"ca": self.text}


def _issue_certificate(
    *,
    subject_name: str,
    issuer_name: str,
    subject_key,
    issuer_key,
    not_valid_after: datetime,
    is_ca: bool,
):
    builder = (
        x509.CertificateBuilder()
        .subject_name(
            x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, subject_name)])
        )
        .issuer_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, issuer_name)]))
        .public_key(subject_key)
        .serial_number(x509.random_serial_number())
        .not_valid_before(datetime.now(tz=UTC) - timedelta(minutes=1))
        .not_valid_after(not_valid_after)
        .add_extension(x509.BasicConstraints(ca=is_ca, path_length=None), critical=True)
        .add_extension(
            x509.KeyUsage(
                digital_signature=True,
                content_commitment=False,
                key_encipherment=False,
                data_encipherment=False,
                key_agreement=False,
                key_cert_sign=is_ca,
                crl_sign=is_ca,
                encipher_only=False,
                decipher_only=False,
            ),
            critical=True,
        )
        .add_extension(
            x509.SubjectKeyIdentifier.from_public_key(subject_key), critical=False
        )
        .add_extension(
            x509.AuthorityKeyIdentifier.from_issuer_public_key(issuer_key.public_key()),
            critical=False,
        )
    )
    return builder.sign(issuer_key, hashes.SHA256())


def _issue_certificate_from_csr(
    csr: x509.CertificateSigningRequest,
    issuer_key,
    *,
    issuer_name: str = "Example Step CA",
):
    builder = (
        x509.CertificateBuilder()
        .subject_name(csr.subject)
        .issuer_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, issuer_name)]))
        .public_key(csr.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(datetime.now(tz=UTC) - timedelta(minutes=1))
        .not_valid_after(datetime.now(tz=UTC) + timedelta(days=7))
        .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True)
        .add_extension(
            x509.KeyUsage(
                digital_signature=True,
                content_commitment=False,
                key_encipherment=False,
                data_encipherment=False,
                key_agreement=False,
                key_cert_sign=False,
                crl_sign=False,
                encipher_only=False,
                decipher_only=False,
            ),
            critical=True,
        )
        .add_extension(
            x509.SubjectKeyIdentifier.from_public_key(csr.public_key()), critical=False
        )
        .add_extension(
            x509.AuthorityKeyIdentifier.from_issuer_public_key(issuer_key.public_key()),
            critical=False,
        )
        .add_extension(
            x509.ExtendedKeyUsage([x509.oid.ExtendedKeyUsageOID.CLIENT_AUTH]),
            critical=False,
        )
    )
    for extension in csr.extensions:
        builder = builder.add_extension(extension.value, extension.critical)
    return builder.sign(issuer_key, hashes.SHA256())


def _fingerprint(certificate: x509.Certificate) -> str:
    return certificate.fingerprint(hashes.SHA256()).hex()


def _certificate_common_name(certificate_pem: str) -> str:
    certificate = x509.load_pem_x509_certificate(certificate_pem.encode("utf-8"))
    values = certificate.subject.get_attributes_for_oid(NameOID.COMMON_NAME)
    return str(values[0].value) if values else "Example Step CA"


def _gateway_snapshot_payload() -> GatewaySnapshotPayload:
    return GatewaySnapshotPayload.model_validate(
        {
            "generated_at": "2026-04-13T00:00:00Z",
            "protocol": {
                "version": GATEWAY_PROTOCOL_VERSION,
                "supported_versions": [GATEWAY_PROTOCOL_VERSION],
            },
            "service": {
                "name": "Inari",
                "version": API_VERSION,
                "agent_id": "agt_test",
                "key_id": "kid_test",
            },
            "security": {
                "mode": "managed",
                "exposure": "loopback",
                "tls_required": False,
                "edge_provider": "direct",
                "certificate_mode": "controller",
                "mutual_tls_mode": "disabled",
                "mutual_tls_enabled": False,
                "certificate_expires_at": None,
            },
            "runtime": {
                "queue": {
                    "total": 0,
                    "queued": 0,
                    "dispatched": 0,
                    "running": 0,
                    "retry_scheduled": 0,
                    "succeeded": 0,
                    "failed": 0,
                    "cancelled": 0,
                },
                "devices": {
                    "count": 0,
                    "online_count": 0,
                    "offline_count": 0,
                    "kind_counts": {},
                    "default_device_id": None,
                    "default_device_name": None,
                },
            },
            "capabilities": {
                "supported_device_commands": ["cut_paper"],
                "supported_controller_actions": ["jobs:cancel", "events:read"],
                "features": ["status_publication", "zenoh_data_plane"],
                "transport": "https+zenoh",
                "client_certificate_present": False,
            },
            "observability": {},
        }
    )


def _http_client_factory(client: object) -> Callable[..., httpx.AsyncClient]:
    return cast(Callable[..., httpx.AsyncClient], lambda **kwargs: client)


def _enrollment_response_payload(
    *,
    controller_actions: tuple[str, ...] = (),
    certificate: dict[str, object] | None = None,
    managed_dispatch: dict[str, object] | None = None,
) -> dict[str, object]:
    return {
        "selected_protocol_version": GATEWAY_PROTOCOL_VERSION,
        "controller": {
            "name": "Controller",
            "instance_id": "controller-1",
        },
        "permissions": {"controller_actions": list(controller_actions)},
        "data_plane": {
            "kind": "zenoh",
            "session_mode": "client",
            "connect_endpoints": ["tls/router.example.com:7447"],
            "namespace": "iot/v1/agents/agt_test",
            "serialization": "json",
            "auth": {"kind": "mtls"},
            "tls": {"close_link_on_expiration": True},
        },
        "certificate": certificate,
        "managed_dispatch": managed_dispatch,
        "enrolled_at": "2026-04-13T00:00:00Z",
    }
