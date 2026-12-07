from __future__ import annotations

import uuid
from typing import Any, Mapping

from sqlalchemy import delete, func, insert, select, update
from sqlalchemy.engine import RowMapping

from ..db.schema import gateway_outbox_table
from ..runtime.models import normalize_timestamp, timestamp_to_iso, utc_now
from ..runtime.store import RuntimeStore, dump_json, load_json
from .models import GatewayOutboxRecord, GatewayOutboxState


class GatewayRepository:
    def __init__(self, store: RuntimeStore) -> None:
        self.store = store

    def enqueue_outbound(
        self,
        *,
        message_type: str,
        payload: Mapping[str, Any],
        correlation_id: str | None = None,
        dedupe_key: str | None = None,
    ) -> GatewayOutboxRecord:
        if dedupe_key is not None:
            existing = self.find_outbox_by_dedupe_key(dedupe_key)
            if existing is not None:
                return existing
        now = utc_now()
        message_id = str(payload.get("message_id") or f"gout_{uuid.uuid4().hex}")
        stmt = insert(gateway_outbox_table).values(
            message_id=message_id,
            message_type=message_type,
            state=GatewayOutboxState.PENDING.value,
            payload_json=dump_json(payload),
            correlation_id=correlation_id,
            dedupe_key=dedupe_key,
            created_at=timestamp_to_iso(now),
            updated_at=timestamp_to_iso(now),
            sent_at=None,
            last_error=None,
        )
        with self.store.connection() as connection:
            connection.execute(stmt)
        return self.get_outbox(message_id) or _missing_outbox(message_id)

    def list_pending_outbox(
        self, *, limit: int = 128
    ) -> tuple[GatewayOutboxRecord, ...]:
        stmt = (
            select(gateway_outbox_table)
            .where(gateway_outbox_table.c.state == GatewayOutboxState.PENDING.value)
            .order_by(
                gateway_outbox_table.c.updated_at.asc(),
                gateway_outbox_table.c.created_at.asc(),
                gateway_outbox_table.c.message_id.asc(),
            )
            .limit(limit)
        )
        with self.store.connection() as connection:
            rows = connection.execute(stmt).mappings().all()
        return tuple(_row_to_outbox(row) for row in rows)

    def discard_pending_outbound(self, message_id: str) -> None:
        """Remove an unpublished event without recording transport delivery."""
        stmt = delete(gateway_outbox_table).where(
            gateway_outbox_table.c.message_id == message_id,
            gateway_outbox_table.c.state == GatewayOutboxState.PENDING.value,
        )
        with self.store.connection() as connection:
            connection.execute(stmt)

    def mark_outbox_sent(self, message_id: str) -> GatewayOutboxRecord | None:
        now = utc_now()
        stmt = (
            update(gateway_outbox_table)
            .where(gateway_outbox_table.c.message_id == message_id)
            .values(
                state=GatewayOutboxState.SENT.value,
                sent_at=timestamp_to_iso(now),
                updated_at=timestamp_to_iso(now),
                last_error=None,
            )
        )
        with self.store.connection() as connection:
            connection.execute(stmt)
        return self.get_outbox(message_id)

    def mark_outbox_failed(
        self, message_id: str, *, detail: str
    ) -> GatewayOutboxRecord | None:
        now = utc_now()
        stmt = (
            update(gateway_outbox_table)
            .where(gateway_outbox_table.c.message_id == message_id)
            .values(
                state=GatewayOutboxState.PENDING.value,
                updated_at=timestamp_to_iso(now),
                last_error=detail,
            )
        )
        with self.store.connection() as connection:
            connection.execute(stmt)
        return self.get_outbox(message_id)

    def get_outbox(self, message_id: str) -> GatewayOutboxRecord | None:
        stmt = select(gateway_outbox_table).where(
            gateway_outbox_table.c.message_id == message_id
        )
        with self.store.connection() as connection:
            row = connection.execute(stmt).mappings().first()
        return _row_to_outbox(row) if row is not None else None

    def find_outbox_by_dedupe_key(self, dedupe_key: str) -> GatewayOutboxRecord | None:
        stmt = (
            select(gateway_outbox_table)
            .where(gateway_outbox_table.c.dedupe_key == dedupe_key)
            .order_by(gateway_outbox_table.c.created_at.desc())
            .limit(1)
        )
        with self.store.connection() as connection:
            row = connection.execute(stmt).mappings().first()
        return _row_to_outbox(row) if row is not None else None

    def summary(self) -> dict[str, int]:
        stmt = select(
            gateway_outbox_table.c.state, func.count().label("total")
        ).group_by(gateway_outbox_table.c.state)
        with self.store.connection() as connection:
            rows = connection.execute(stmt).mappings().all()
        return {f"outbox_{row['state']}": int(row["total"]) for row in rows}


def _row_to_outbox(row: RowMapping | Mapping[str, Any]) -> GatewayOutboxRecord:
    return GatewayOutboxRecord(
        message_id=str(row["message_id"]),
        message_type=str(row["message_type"]),
        state=GatewayOutboxState(str(row["state"])),
        payload=load_json(str(row["payload_json"])),
        created_at=normalize_timestamp(str(row["created_at"])) or utc_now(),
        updated_at=normalize_timestamp(str(row["updated_at"])) or utc_now(),
        correlation_id=str(row["correlation_id"])
        if row["correlation_id"] is not None
        else None,
        dedupe_key=str(row["dedupe_key"]) if row["dedupe_key"] is not None else None,
        sent_at=normalize_timestamp(str(row["sent_at"]))
        if row["sent_at"] is not None
        else None,
        last_error=str(row["last_error"]) if row["last_error"] is not None else None,
    )


def _missing_outbox(message_id: str) -> GatewayOutboxRecord:
    raise LookupError(f"Missing gateway outbox message {message_id!r}.")
