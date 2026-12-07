from __future__ import annotations

from datetime import datetime
from enum import StrEnum
from typing import Annotated, Literal

from pydantic import (
    BaseModel,
    ConfigDict,
    Field,
    JsonValue,
    TypeAdapter,
    StringConstraints,
)

from ..gateway.models import (
    MutualTlsMode,
    UpstreamCertificateMode,
    UpstreamDataPlaneKind,
    UpstreamEdgeProvider,
    ZenohDataPlaneAuthKind,
    ZenohSerialization,
    ZenohSessionMode,
)
from ..security.models import GatewayExposure, GatewayMode
from ..core.version import GATEWAY_PROTOCOL_VERSION, SUPPORTED_GATEWAY_PROTOCOL_VERSIONS


class GatewayProtocolModel(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)


type JsonObject = dict[str, JsonValue]
JSON_OBJECT_ADAPTER = TypeAdapter(JsonObject)


class GatewayMessageType(StrEnum):
    AGENT_RUNTIME_EVENT = "agent.runtime.event"
    AGENT_STATUS_SNAPSHOT = "agent.status.snapshot"
    AGENT_ERROR = "agent.error"


class GatewayProtocolDescriptor(GatewayProtocolModel):
    version: str = GATEWAY_PROTOCOL_VERSION
    supported_versions: tuple[str, ...] = SUPPORTED_GATEWAY_PROTOCOL_VERSIONS


class GatewayCapabilityDescriptor(GatewayProtocolModel):
    features: tuple[str, ...]
    transport: str = "https+zenoh"
    client_certificate_present: bool = False


class GatewaySecurityDescriptor(GatewayProtocolModel):
    mode: GatewayMode
    exposure: GatewayExposure
    tls_required: bool
    edge_provider: UpstreamEdgeProvider
    certificate_mode: UpstreamCertificateMode
    mutual_tls_mode: MutualTlsMode
    mutual_tls_enabled: bool
    certificate_expires_at: datetime | None = None


class GatewayServiceDescriptor(GatewayProtocolModel):
    name: str | None = None
    version: str | None = None
    agent_id: str | None = None
    key_id: str | None = None


class GatewayDeviceSummary(GatewayProtocolModel):
    count: int
    online_count: int
    offline_count: int
    kind_counts: dict[str, int]
    default_device_id: str | None = None
    default_device_name: str | None = None


class GatewayDeviceInventoryItem(GatewayProtocolModel):
    device_id: str
    kind: str
    device_class: str
    display_name: str
    system_name: str
    driver_key: str
    connection_state: str
    transport: Literal["spooler", "network", "usb", "hid", "serial"]
    identity_digest: Annotated[str, StringConstraints(pattern=r"^[0-9a-f]{64}$")]
    capabilities: tuple[str, ...] = ()
    metadata: JsonObject = Field(default_factory=dict)


class GatewayDeviceInventory(GatewayProtocolModel):
    devices: tuple[GatewayDeviceInventoryItem, ...] = ()


class GatewayQueueSummary(GatewayProtocolModel):
    total: int
    queued: int = 0
    dispatched: int = 0
    running: int = 0
    retry_scheduled: int = 0
    succeeded: int = 0
    failed: int = 0
    cancelled: int = 0


class GatewayRuntimeSummary(GatewayProtocolModel):
    queue: GatewayQueueSummary
    devices: GatewayDeviceSummary
    inventory: GatewayDeviceInventory = Field(default_factory=GatewayDeviceInventory)


class GatewayRuntimeEventPayload(GatewayProtocolModel):
    sequence: int
    resource_kind: str
    resource_id: str
    event_type: str
    occurred_at: datetime
    payload: JsonObject = Field(default_factory=dict)


class GatewayControllerInfo(GatewayProtocolModel):
    name: str | None = None
    instance_id: str | None = None


class GatewaySnapshotPayload(GatewayProtocolModel):
    generated_at: datetime
    protocol: GatewayProtocolDescriptor
    service: GatewayServiceDescriptor
    security: GatewaySecurityDescriptor
    runtime: GatewayRuntimeSummary
    capabilities: GatewayCapabilityDescriptor
    observability: JsonObject = Field(default_factory=dict)


class Ed25519PublicJwk(GatewayProtocolModel):
    kty: Literal["OKP"] = "OKP"
    crv: Literal["Ed25519"] = "Ed25519"
    x: str
    kid: str
    alg: Literal["EdDSA"] = "EdDSA"
    use: Literal["sig"] = "sig"


class CertificateTrustPayload(GatewayProtocolModel):
    root_fingerprint: str | None = None


class CertificateBootstrapAuthPayload(GatewayProtocolModel):
    type: Literal["ott"] = "ott"
    token: str | None = None
    expires_at: datetime | None = None


class StepCaCertificateEnrollmentPayload(GatewayProtocolModel):
    base_url: str
    trust: CertificateTrustPayload | None = None
    bootstrap_auth: CertificateBootstrapAuthPayload | None = None
    subject: str | None = None
    authorized_sans: tuple[str, ...] = ()
    requires_mutual_tls_after_issuance: bool = True


class ControllerCertificatePayload(GatewayProtocolModel):
    mode: Literal[UpstreamCertificateMode.CONTROLLER]
    client_certificate_pem: str
    ca_certificate_pem: str | None = None


class StepCaCertificatePayload(GatewayProtocolModel):
    mode: Literal[UpstreamCertificateMode.STEP_CA]
    enrollment: StepCaCertificateEnrollmentPayload


EnrollmentCertificatePayload = Annotated[
    ControllerCertificatePayload | StepCaCertificatePayload,
    Field(discriminator="mode"),
]


class EnrollmentDataPlaneAuthPayload(GatewayProtocolModel):
    kind: ZenohDataPlaneAuthKind = ZenohDataPlaneAuthKind.MTLS


class EnrollmentDataPlaneTlsPayload(GatewayProtocolModel):
    close_link_on_expiration: bool = True


class EnrollmentDataPlanePayload(GatewayProtocolModel):
    kind: UpstreamDataPlaneKind = UpstreamDataPlaneKind.ZENOH
    session_mode: ZenohSessionMode = ZenohSessionMode.CLIENT
    connect_endpoints: tuple[str, ...]
    namespace: str
    serialization: ZenohSerialization = ZenohSerialization.JSON
    auth: EnrollmentDataPlaneAuthPayload = Field(
        default_factory=EnrollmentDataPlaneAuthPayload
    )
    tls: EnrollmentDataPlaneTlsPayload = Field(
        default_factory=EnrollmentDataPlaneTlsPayload
    )


class EnrollmentRequestPayload(GatewayProtocolModel):
    protocol: GatewayProtocolDescriptor = Field(
        default_factory=GatewayProtocolDescriptor
    )
    agent_id: str
    key_id: str
    public_jwk: Ed25519PublicJwk
    csr_pem: str
    snapshot: GatewaySnapshotPayload


class EnrollmentResponsePayload(GatewayProtocolModel):
    selected_protocol_version: str = GATEWAY_PROTOCOL_VERSION
    controller: GatewayControllerInfo | None = None
    data_plane: EnrollmentDataPlanePayload
    certificate: EnrollmentCertificatePayload | None = None
    enrolled_at: datetime


class AgentRuntimeEventMessage(GatewayProtocolModel):
    type: Literal[GatewayMessageType.AGENT_RUNTIME_EVENT] = (
        GatewayMessageType.AGENT_RUNTIME_EVENT
    )
    message_id: str
    occurred_at: datetime
    event: GatewayRuntimeEventPayload


class AgentStatusSnapshotMessage(GatewayProtocolModel):
    type: Literal[GatewayMessageType.AGENT_STATUS_SNAPSHOT] = (
        GatewayMessageType.AGENT_STATUS_SNAPSHOT
    )
    message_id: str
    snapshot: GatewaySnapshotPayload


class AgentErrorMessage(GatewayProtocolModel):
    type: Literal[GatewayMessageType.AGENT_ERROR] = GatewayMessageType.AGENT_ERROR
    message_id: str
    occurred_at: datetime
    code: str
    detail: str
    retriable: bool = False


AgentPublicationMessage = Annotated[
    AgentRuntimeEventMessage | AgentStatusSnapshotMessage | AgentErrorMessage,
    Field(discriminator="type"),
]

AGENT_PUBLICATION_ADAPTER = TypeAdapter(AgentPublicationMessage)
