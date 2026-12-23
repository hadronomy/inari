from __future__ import annotations

from datetime import datetime
import os
import re
from urllib.parse import urlsplit, urlunsplit

from .http_client import JsonHttpClient, RemoteServiceError, https_url
from .openbao import build_openbao_client
from .workload_identity import WorkloadScope, WorkloadTokenProvider


_IDENTIFIER = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}\Z")


def identifier(value: object) -> str:
    if not isinstance(value, str) or not _IDENTIFIER.fullmatch(value):
        raise RemoteServiceError("The Controller returned an invalid identifier.")
    return value


def utc_datetime(value: object) -> datetime:
    if not isinstance(value, str):
        raise RemoteServiceError("The Controller returned an invalid timestamp.")
    try:
        parsed = datetime.fromisoformat(value)
    except ValueError:
        raise RemoteServiceError(
            "The Controller returned an invalid timestamp."
        ) from None
    if parsed.tzinfo is None or parsed.utcoffset() is None:
        raise RemoteServiceError("The Controller returned a timestamp without a timezone.")
    return parsed


class ControllerClient:
    """Read the company inventory from the Controller as the Odoo workload."""

    def __init__(self, http: JsonHttpClient, tokens: WorkloadTokenProvider) -> None:
        self._http = http
        self._tokens = tokens
        self.scope = tokens.scope

    def __enter__(self) -> ControllerClient:
        return self

    def __exit__(self, *_exc) -> None:
        self._http.close()
        self._tokens.close()

    def _get(self, path: str):
        # One retry covers a token that the issuer revoked or rotated early.
        for attempt in range(2):
            headers = {"Authorization": f"Bearer {self._tokens.token()}"}
            try:
                return self._http.request("GET", path, headers=headers)
            except RemoteServiceError as error:
                if error.status != 401 or attempt:
                    raise
                self._tokens.invalidate()
        raise AssertionError("authentication retry did not return")

    def inventory(self):
        from .inventory import inventory

        return inventory(self._get("/api/inari/v1/workload/inventory"), self.scope)


def build_controller_client(
    *,
    database: str,
    company_id: int,
    organization_id: str,
    client_id: str,
    issuer: str,
    controller: str,
) -> ControllerClient:
    scope = WorkloadScope(database, str(company_id), organization_id)
    issuer_parts = urlsplit(https_url(issuer))
    openbao, tokens = build_openbao_client()
    return ControllerClient(
        JsonHttpClient(
            controller,
            ca_certificate=os.environ.get("INARI_CONTROLLER_CACERT", True),
            response_limit=16 * 1024 * 1024,
        ),
        WorkloadTokenProvider(
            scope=scope,
            issuer=issuer,
            client_id=client_id,
            openbao=openbao,
            openbao_tokens=tokens,
            http=JsonHttpClient(
                urlunsplit(("https", issuer_parts.netloc, "", "", "")),
                ca_certificate=os.environ.get("INARI_OIDC_CACERT", True),
                response_limit=65536,
            ),
            credential_mount=os.environ.get("INARI_OPENBAO_CREDENTIAL_MOUNT", "secret"),
        ),
    )
