from __future__ import annotations

import uuid

from ...local_api.schemas import RuntimeEventResponse
from ...runtime.events import EventHub
from ..protocol import AgentRuntimeEventMessage
from ..repositories import GatewayRepository
from ..sharing import DeviceSharingPolicy


class GatewayRuntimeEventForwarder:
    def __init__(
        self,
        *,
        event_hub: EventHub,
        gateway_repository: GatewayRepository,
        sharing_policy: DeviceSharingPolicy,
    ) -> None:
        self.event_hub = event_hub
        self.gateway_repository = gateway_repository
        self.sharing_policy = sharing_policy

    async def run_forever(self) -> None:
        async for event in self.event_hub.iter_events():
            if event.resource_kind == "device" and not self.sharing_policy.is_shared(
                event.resource_id
            ):
                continue
            if event.resource_kind == "job" and not self.sharing_policy.is_shared(
                str(event.payload.get("device_id", ""))
            ):
                continue
            message = AgentRuntimeEventMessage(
                message_id=_message_id("gevt"),
                occurred_at=event.occurred_at,
                event=RuntimeEventResponse.from_domain(event).model_dump(mode="json"),
            )
            self.gateway_repository.enqueue_outbound(
                message_type=message.type,
                payload=message.model_dump(mode="json"),
                dedupe_key=f"runtime-event:{event.resource_kind}:{event.sequence}",
            )


def _message_id(prefix: str) -> str:
    return f"{prefix}_{uuid.uuid4().hex}"
