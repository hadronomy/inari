from __future__ import annotations

from collections.abc import Awaitable, Callable, Sequence
from typing import Protocol

from ..models import GatewayEnrollmentRecord
from ..protocol import AgentPublicationMessage, AgentStatusSnapshotMessage


class GatewayDataPlaneTransport(Protocol):
    async def run_forever(
        self,
        *,
        enrollment: GatewayEnrollmentRecord,
        on_connected: Callable[[], Awaitable[None]],
    ) -> None: ...

    async def publish_status(
        self,
        *,
        enrollment: GatewayEnrollmentRecord,
        message: AgentStatusSnapshotMessage,
    ) -> None: ...

    async def publish_publications(
        self,
        *,
        enrollment: GatewayEnrollmentRecord,
        messages: Sequence[AgentPublicationMessage],
    ) -> None: ...

    async def close(self) -> None: ...
