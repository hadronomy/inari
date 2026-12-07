from __future__ import annotations

import json
import sqlite3
from pathlib import Path

from alembic import command
from typer.testing import CliRunner

from inari.cli import app
from inari.db.migrations import DatabaseMigrator
from inari.gateway.protocol import AGENT_PUBLICATION_ADAPTER

DATA_DIR = Path(__file__).parent / "data"


def test_migrator_upgrades_empty_database_to_head(tmp_path: Path) -> None:
    database_path = tmp_path / "runtime.sqlite3"
    expected_revision = _head_revision(database_path)

    result = DatabaseMigrator(database_path).ensure_current()

    assert result.current_revision == expected_revision
    assert result.backup_path is None
    assert result.migrated is True
    with sqlite3.connect(database_path) as connection:
        revision = connection.execute(
            "SELECT version_num FROM alembic_version"
        ).fetchone()
        drawer_columns = {
            row[1] for row in connection.execute("PRAGMA table_info(drawer_intents)")
        }
        drawer_indexes = {
            row[1] for row in connection.execute("PRAGMA index_list(drawer_intents)")
        }
        stream_state = connection.execute(
            "SELECT id, current_sequence FROM device_stream_state"
        ).fetchone()
        stream_generation_columns = {
            row[1]
            for row in connection.execute(
                "PRAGMA table_info(device_stream_generations)"
            )
        }
        admission_columns = {
            row[1]
            for row in connection.execute("PRAGMA table_info(device_work_admissions)")
        }
        tables = {
            row[0]
            for row in connection.execute(
                "SELECT name FROM sqlite_master WHERE type = 'table'"
            )
        }
        outbox_columns = {
            row[1] for row in connection.execute("PRAGMA table_info(gateway_outbox)")
        }
    assert revision == (expected_revision,)
    assert {
        "intent_id",
        "pos_session_id",
        "action_sequence",
        "reason",
        "state_version",
        "fingerprint",
    }.issubset(drawer_columns)
    assert "uq_drawer_intents_scope_identity" in drawer_indexes
    assert "uq_drawer_intents_action" in drawer_indexes
    assert stream_state == (1, 0)
    assert stream_generation_columns == {"scope_digest", "generation"}
    assert "managed_work_id" in admission_columns
    assert tables.isdisjoint(
        {
            "gateway_inbound_commands",
            "gateway_managed_dispatch_state",
            "gateway_print_job_cursors",
        }
    )
    assert "recipient_scope" not in outbox_columns


def test_migrator_stamps_legacy_unversioned_database_and_creates_backup(
    tmp_path: Path,
) -> None:
    database_path = _create_legacy_database(tmp_path / "legacy.sqlite3")
    migrator = DatabaseMigrator(database_path)
    expected_revision = _head_revision(database_path)

    result = migrator.ensure_current()

    assert result.stamped_legacy is True
    assert result.current_revision == expected_revision
    assert result.backup_path is not None
    assert result.backup_path.exists()
    with sqlite3.connect(database_path) as connection:
        revision = connection.execute(
            "SELECT version_num FROM alembic_version"
        ).fetchone()
        device_count = connection.execute("SELECT COUNT(*) FROM devices").fetchone()
        migrated_device = connection.execute(
            """
            SELECT id, identity_transport, identity_os_instance_id
            FROM devices
            """
        ).fetchone()
        outbox_state = connection.execute(
            "SELECT state FROM gateway_outbox WHERE message_id = ?",
            ("msg_legacy_ack",),
        ).fetchone()
        columns = {
            row[1] for row in connection.execute("PRAGMA table_info(gateway_outbox)")
        }
    assert revision == (expected_revision,)
    assert device_count == (1,)
    assert migrated_device is not None
    assert migrated_device[0].startswith("dev_")
    assert len(migrated_device[0]) == 36
    assert migrated_device[1:] == ("spooler", "legacy-name:Legacy Printer")
    assert outbox_state == ("sent",)
    assert "acknowledged_at" not in columns


def test_db_cli_upgrade_and_current_commands(tmp_path: Path) -> None:
    config_path = _write_config(tmp_path)
    runner = CliRunner()
    expected_revision = _head_revision(tmp_path / "runtime.sqlite3")

    upgrade_result = runner.invoke(app, ["db", "upgrade", "--config", str(config_path)])
    assert upgrade_result.exit_code == 0, upgrade_result.output
    assert expected_revision in upgrade_result.output

    current_result = runner.invoke(app, ["db", "current", "--config", str(config_path)])
    assert current_result.exit_code == 0, current_result.output
    assert current_result.output.strip() == expected_revision


def _create_legacy_database(database_path: Path) -> Path:
    database_path.parent.mkdir(parents=True, exist_ok=True)
    schema = (DATA_DIR / "legacy_runtime_schema.sql").read_text(encoding="utf-8")
    with sqlite3.connect(database_path) as connection:
        connection.executescript(schema)
        connection.execute(
            """
            INSERT INTO devices (
                id, kind, driver_key, name, connection_state,
                first_seen_at, last_seen_at, updated_at,
                is_default, preferred_transport, capabilities_json, metadata_json
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                "dev_legacy_1",
                "printer",
                "legacy.driver",
                "Legacy Printer",
                "online",
                "2026-04-13T00:00:00Z",
                "2026-04-13T00:00:00Z",
                "2026-04-13T00:00:00Z",
                1,
                "raw",
                "{}",
                "{}",
            ),
        )
        connection.execute(
            """
            INSERT INTO gateway_outbox (
                message_id, message_type, state, payload_json, correlation_id, dedupe_key,
                created_at, updated_at, sent_at, acknowledged_at, last_error
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                "msg_legacy_ack",
                "agent.runtime.event",
                "acknowledged",
                "{}",
                None,
                None,
                "2026-04-13T00:00:00Z",
                "2026-04-13T00:00:00Z",
                "2026-04-13T00:00:01Z",
                "2026-04-13T00:00:02Z",
                None,
            ),
        )
    return database_path


def _write_config(tmp_path: Path) -> Path:
    config_path = tmp_path / "inari.toml"
    config_path.write_text(
        '[storage]\ndata_dir = "."\ndatabase_path = "./runtime.sqlite3"\n',
        encoding="utf-8",
    )
    return config_path


def _head_revision(database_path: Path) -> str:
    migrator = DatabaseMigrator(database_path)
    return migrator._head_revision(migrator._build_alembic_config())


def test_remove_managed_dispatch_strips_command_fields_from_pending_publications(
    tmp_path: Path,
) -> None:
    database_path = tmp_path / "runtime.sqlite3"
    migrator = DatabaseMigrator(database_path)
    config = migrator._build_alembic_config()
    command.upgrade(config, "20261008_0019")
    event = {
        "type": "agent.runtime.event",
        "message_id": "msg_device",
        "occurred_at": "2026-12-01T00:00:00Z",
        "event": {
            "sequence": 1,
            "event_type": "device.updated",
            "resource_kind": "device",
            "resource_id": "dev_1",
            "occurred_at": "2026-12-01T00:00:00Z",
            "payload": {},
        },
        "command_id": None,
        "job_id": None,
    }
    error = {
        "type": "agent.error",
        "message_id": "msg_error",
        "occurred_at": "2026-12-01T00:00:00Z",
        "code": "device_unavailable",
        "detail": "offline",
        "command_id": "cmd_1",
        "retriable": True,
    }
    with sqlite3.connect(database_path) as connection:
        for message in (event, error):
            connection.execute(
                """
                INSERT INTO gateway_outbox (
                    message_id, message_type, state, payload_json,
                    created_at, updated_at
                ) VALUES (?, ?, 'pending', ?, ?, ?)
                """,
                (
                    message["message_id"],
                    message["type"],
                    json.dumps(message),
                    "2026-12-01T00:00:00Z",
                    "2026-12-01T00:00:00Z",
                ),
            )

    command.upgrade(config, "20261207_0020")

    with sqlite3.connect(database_path) as connection:
        payloads = [
            json.loads(row[0])
            for row in connection.execute(
                "SELECT payload_json FROM gateway_outbox ORDER BY message_id"
            )
        ]
    assert len(payloads) == 2
    for payload in payloads:
        assert "command_id" not in payload
        assert "job_id" not in payload
        AGENT_PUBLICATION_ADAPTER.validate_python(payload)
