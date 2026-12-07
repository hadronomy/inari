from __future__ import annotations

import asyncio
import json
from collections.abc import Awaitable, Callable, Sequence
from pathlib import Path
from typing import Any

import zenoh

from ...config import AgentSettings
from ...core.exceptions import AgentError
from ...security.certificates.store import CertificateLifecycleService
from ..models import (
    GatewayEnrollmentRecord,
    UpstreamCertificateMode,
    ZenohDataPlaneAuthKind,
)
from ..protocol import (
    AGENT_PUBLICATION_ADAPTER,
    AgentErrorMessage,
    AgentPublicationMessage,
    AgentRuntimeEventMessage,
    AgentStatusSnapshotMessage,
)
from .codecs import dump_json_payload
from .keyspace import GatewayZenohKeyspace


class ZenohGatewayTransport:
    def __init__(
        self,
        *,
        settings: AgentSettings,
        certificate_service: CertificateLifecycleService,
        session_open: Callable[[Any], Any] | None = None,
        config_factory: Callable[[], Any] | None = None,
    ) -> None:
        self.settings = settings
        self.certificate_service = certificate_service
        self._session_open = session_open or zenoh.open
        self._config_factory = config_factory or zenoh.Config
        self._session: Any | None = None
        self._presence_token: Any | None = None
        self._lock = asyncio.Lock()
        self._runtime_resources_ready = False
        self._fingerprint: tuple[object, ...] | None = None
        self._session_closed: asyncio.Event | None = None

    async def run_forever(
        self,
        *,
        enrollment: GatewayEnrollmentRecord,
        on_connected: Callable[[], Awaitable[None]],
    ) -> None:
        """Hold the session and its presence token until the session closes.

        Closing the transport, or reopening it for a different session, ends
        the run so the caller can admit the next session again.
        """
        closed = await self._ensure_runtime_resources(enrollment)
        await on_connected()
        await closed.wait()

    async def publish_status(
        self,
        *,
        enrollment: GatewayEnrollmentRecord,
        message: AgentStatusSnapshotMessage,
    ) -> None:
        await self._ensure_runtime_resources(enrollment)
        await self._put_json(
            self._keyspace(enrollment).status_latest(),
            message.model_dump(mode="json"),
        )

    async def publish_publications(
        self,
        *,
        enrollment: GatewayEnrollmentRecord,
        messages: Sequence[AgentPublicationMessage],
    ) -> None:
        await self._ensure_runtime_resources(enrollment)
        keyspace = self._keyspace(enrollment)
        for message in messages:
            key = _publication_key(keyspace, message)
            await self._put_json(key, message.model_dump(mode="json"))

    async def close(self) -> None:
        async with self._lock:
            await self._close_locked()

    async def _ensure_runtime_resources(
        self, enrollment: GatewayEnrollmentRecord
    ) -> asyncio.Event:
        """Open the session and its presence token; return its close signal."""
        async with self._lock:
            closed = await self._ensure_session_locked(enrollment)
            if self._runtime_resources_ready:
                return closed
            session = self._session
            assert session is not None
            self._presence_token = await asyncio.to_thread(
                session.liveliness().declare_token,
                self._keyspace(enrollment).presence(),
            )
            self._runtime_resources_ready = True
            return closed

    async def _ensure_session_locked(
        self, enrollment: GatewayEnrollmentRecord
    ) -> asyncio.Event:
        fingerprint = self._session_fingerprint(enrollment)
        if (
            self._session is not None
            and self._session_closed is not None
            and self._fingerprint == fingerprint
        ):
            return self._session_closed
        await self._close_locked()
        config = self._build_config(enrollment)
        self._session = await asyncio.to_thread(self._session_open, config)
        self._fingerprint = fingerprint
        self._session_closed = asyncio.Event()
        return self._session_closed

    async def _close_locked(self) -> None:
        presence_token = self._presence_token
        session = self._session
        session_closed = self._session_closed
        self._presence_token = None
        self._session = None
        self._session_closed = None
        self._fingerprint = None
        self._runtime_resources_ready = False
        if session_closed is not None:
            session_closed.set()
        if presence_token is not None:
            await asyncio.to_thread(presence_token.undeclare)
        if session is not None:
            await asyncio.to_thread(session.close)

    async def _put_json(self, key_expr: str, payload: dict[str, Any]) -> None:
        session = self._session
        if session is None:
            raise RuntimeError("Zenoh session is not connected.")
        await asyncio.to_thread(
            session.put,
            key_expr,
            dump_json_payload(payload),
            encoding=zenoh.Encoding.APPLICATION_JSON,
        )

    def _keyspace(self, enrollment: GatewayEnrollmentRecord) -> GatewayZenohKeyspace:
        return GatewayZenohKeyspace(enrollment.data_plane.namespace)

    def _build_config(self, enrollment: GatewayEnrollmentRecord):
        config = self._config_factory()
        config.insert_json5(
            "mode", json.dumps(enrollment.data_plane.session_mode.value)
        )
        config.insert_json5(
            "connect/endpoints",
            dump_json_payload(list(enrollment.data_plane.connect_endpoints)),
        )
        root_ca = self._root_ca_path(enrollment)
        if root_ca is not None:
            config.insert_json5(
                "transport/link/tls/root_ca_certificate",
                json.dumps(str(root_ca)),
            )
        if enrollment.data_plane.close_link_on_expiration:
            config.insert_json5(
                "transport/link/tls/close_link_on_expiration",
                "true",
            )
        if enrollment.data_plane.auth_kind is ZenohDataPlaneAuthKind.MTLS:
            cert_path, key_path, _ = self.certificate_service.current_cert_chain()
            if cert_path is None or key_path is None:
                raise AgentError(
                    "UPSTREAM_CLIENT_CERTIFICATE_MISSING",
                    "Managed Zenoh transport requires a client certificate before connecting.",
                    status_code=503,
                )
            config.insert_json5("transport/link/tls/enable_mtls", "true")
            config.insert_json5(
                "transport/link/tls/connect_private_key",
                json.dumps(str(key_path)),
            )
            config.insert_json5(
                "transport/link/tls/connect_certificate",
                json.dumps(str(cert_path)),
            )
        return config

    def _root_ca_path(self, enrollment: GatewayEnrollmentRecord) -> Path | None:
        _, _, managed_ca_path = self.certificate_service.current_cert_chain()
        if enrollment.certificate_mode is UpstreamCertificateMode.STEP_CA:
            if managed_ca_path is None:
                raise AgentError(
                    "UPSTREAM_CA_MISSING",
                    "The managed data plane requires its pinned CA root.",
                    status_code=503,
                )
            return managed_ca_path
        if managed_ca_path is not None and self.settings.upstream_trust_client_ca:
            return managed_ca_path
        return self.settings.tls_ca_path

    def _session_fingerprint(
        self, enrollment: GatewayEnrollmentRecord
    ) -> tuple[object, ...]:
        cert_path, key_path, ca_path = self.certificate_service.current_cert_chain()
        certificate = self.certificate_service.current_certificate()
        return (
            enrollment.data_plane.session_mode.value,
            tuple(enrollment.data_plane.connect_endpoints),
            enrollment.data_plane.namespace,
            enrollment.data_plane.auth_kind.value,
            enrollment.data_plane.close_link_on_expiration,
            str(cert_path) if cert_path is not None else None,
            str(key_path) if key_path is not None else None,
            str(ca_path) if ca_path is not None else None,
            certificate.serial_number if certificate is not None else None,
            str(self.settings.tls_ca_path)
            if self.settings.tls_ca_path is not None
            else None,
        )


def _publication_key(
    keyspace: GatewayZenohKeyspace,
    message: AgentPublicationMessage,
) -> str:
    AGENT_PUBLICATION_ADAPTER.validate_python(message.model_dump(mode="json"))
    if isinstance(message, AgentRuntimeEventMessage):
        return keyspace.event(message.message_id)
    if isinstance(message, AgentErrorMessage):
        return keyspace.error(message.message_id)
    if isinstance(message, AgentStatusSnapshotMessage):
        return keyspace.status_latest()
    raise TypeError(f"Unsupported publication type {type(message).__name__}.")
