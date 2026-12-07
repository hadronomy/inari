import importlib.util
from pathlib import Path
import sqlite3


def _migration():
    path = Path(__file__).parents[1] / 'inari_devices/migrations/19.0.1.4.0/pre-migrate.py'
    spec = importlib.util.spec_from_file_location('report_migration', path)
    migration = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(migration)
    return migration


def _schema(connection):
    connection.execute('PRAGMA foreign_keys = ON')
    connection.executescript(
        """
        CREATE TABLE inari_device_binding (
            id INTEGER PRIMARY KEY, purpose TEXT, scope_type TEXT,
            active_revision_id INTEGER REFERENCES inari_device_binding_revision(id),
            latest_observed_test_id INTEGER REFERENCES inari_device_test_result(id),
            latest_passed_test_id INTEGER REFERENCES inari_device_test_result(id)
        );
        CREATE TABLE inari_device_binding_revision (
            id INTEGER PRIMARY KEY,
            binding_id INTEGER NOT NULL REFERENCES inari_device_binding(id),
            latest_observed_test_id INTEGER REFERENCES inari_device_test_result(id),
            latest_passed_test_id INTEGER REFERENCES inari_device_test_result(id)
        );
        CREATE TABLE inari_device_test_result (
            id INTEGER PRIMARY KEY,
            binding_revision_id INTEGER NOT NULL REFERENCES inari_device_binding_revision(id)
        );
        CREATE TABLE inari_print_intent (
            id INTEGER PRIMARY KEY, origin_type TEXT, document_kind TEXT,
            binding_revision_id INTEGER NOT NULL REFERENCES inari_device_binding_revision(id)
        );
        CREATE TABLE inari_print_audit (
            id INTEGER PRIMARY KEY,
            print_intent_id INTEGER NOT NULL REFERENCES inari_print_intent(id),
            binding_revision_id INTEGER NOT NULL REFERENCES inari_device_binding_revision(id)
        );
        CREATE TABLE inari_recovery_task (
            id INTEGER PRIMARY KEY,
            print_intent_id INTEGER NOT NULL REFERENCES inari_print_intent(id)
        );
        """
    )


def test_report_bindings_and_their_work_leave_and_pos_records_stay():
    with sqlite3.connect(':memory:', isolation_level=None) as connection:
        _schema(connection)
        connection.executescript(
            """
            INSERT INTO inari_device_binding VALUES
                (1, 'pos_receipt', 'pos_config', NULL, NULL, NULL),
                (2, 'report_pdf', 'site', NULL, NULL, NULL),
                (3, 'stock_label', 'site', NULL, NULL, NULL);
            INSERT INTO inari_device_binding_revision VALUES
                (11, 1, NULL, NULL), (12, 2, NULL, NULL), (13, 3, NULL, NULL);
            INSERT INTO inari_device_test_result VALUES (21, 11), (22, 12);
            UPDATE inari_device_binding_revision
            SET latest_observed_test_id = id + 10, latest_passed_test_id = id + 10
            WHERE id IN (11, 12);
            UPDATE inari_device_binding
            SET active_revision_id = id + 10,
                latest_observed_test_id = CASE WHEN id < 3 THEN id + 20 END,
                latest_passed_test_id = CASE WHEN id < 3 THEN id + 20 END;
            INSERT INTO inari_print_intent VALUES
                (31, 'pos', 'receipt_image', 11),
                (32, 'report', 'report_pdf', 12),
                (33, 'report', 'label_document', 13);
            INSERT INTO inari_print_audit VALUES (41, 31, 11), (42, 32, 12), (43, 33, 13);
            INSERT INTO inari_recovery_task VALUES (51, 31), (52, 32);
            """
        )

        _migration().delete_report_records(connection)

        assert connection.execute('PRAGMA foreign_key_check').fetchall() == []
        tables = {
            'inari_device_binding': [(1,)],
            'inari_device_binding_revision': [(11,)],
            'inari_device_test_result': [(21,)],
            'inari_print_intent': [(31,)],
            'inari_print_audit': [(41,)],
            'inari_recovery_task': [(51,)],
        }
        for table, ids in tables.items():
            assert connection.execute(f'SELECT id FROM {table} ORDER BY id').fetchall() == ids, table
        assert connection.execute(
            'SELECT active_revision_id, latest_passed_test_id FROM inari_device_binding'
        ).fetchone() == (11, 21)
