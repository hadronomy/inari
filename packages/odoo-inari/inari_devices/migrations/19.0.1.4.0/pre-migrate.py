REMOVED_TABLES = (
    "inari_report_sequence_document",
    "inari_report_sequence",
    "inari_report_binding",
    "inari_managed_work",
    "inari_webhook_delivery",
    "inari_reconciliation_cursor",
)

# Bindings for report PDFs, stock labels, or a whole Site, and every record
# that depends on them. Their selection values no longer exist, so the rows
# could neither display nor reprint after the upgrade.
REPORT_BINDINGS = """
    SELECT id FROM inari_device_binding
    WHERE purpose IN ('report_pdf', 'stock_label') OR scope_type = 'site'
"""
REPORT_REVISIONS = f"""
    SELECT id FROM inari_device_binding_revision
    WHERE binding_id IN ({REPORT_BINDINGS})
"""
REPORT_INTENTS = f"""
    SELECT id FROM inari_print_intent
    WHERE origin_type = 'report'
       OR document_kind IN ('report_pdf', 'label_document')
       OR binding_revision_id IN ({REPORT_REVISIONS})
"""


def migrate(cr, _version):
    # The removed models keep their tables after an upgrade, and they hold
    # RESTRICT foreign keys on Print Intents and Binding Revisions. They go
    # first so the report records below can go too.
    cr.execute(f"DROP TABLE IF EXISTS {', '.join(REMOVED_TABLES)} CASCADE")
    cr.execute("ALTER TABLE inari_print_intent DROP COLUMN IF EXISTS managed_work_id")
    cr.execute("ALTER TABLE inari_print_audit DROP COLUMN IF EXISTS managed_work_id")
    delete_report_records(cr)


def delete_report_records(cr):
    """Delete report-era bindings and work in foreign-key order.

    Managed Work never ran in production, so these rows exist only on test
    databases. Bindings, revisions, and test results point at each other, so
    the cross references are cleared before the rows go.
    """
    cr.execute(
        f"DELETE FROM inari_recovery_task WHERE print_intent_id IN ({REPORT_INTENTS})"
    )
    cr.execute(
        f"""
        DELETE FROM inari_print_audit
        WHERE print_intent_id IN ({REPORT_INTENTS})
           OR binding_revision_id IN ({REPORT_REVISIONS})
        """
    )
    cr.execute(f"DELETE FROM inari_print_intent WHERE id IN ({REPORT_INTENTS})")
    cr.execute(
        f"""
        UPDATE inari_device_binding
        SET active_revision_id = NULL,
            latest_observed_test_id = NULL,
            latest_passed_test_id = NULL
        WHERE id IN ({REPORT_BINDINGS})
        """
    )
    cr.execute(
        f"""
        UPDATE inari_device_binding_revision
        SET latest_observed_test_id = NULL, latest_passed_test_id = NULL
        WHERE id IN ({REPORT_REVISIONS})
        """
    )
    cr.execute(
        f"""
        DELETE FROM inari_device_test_result
        WHERE binding_revision_id IN ({REPORT_REVISIONS})
        """
    )
    cr.execute(
        f"DELETE FROM inari_device_binding_revision WHERE id IN ({REPORT_REVISIONS})"
    )
    cr.execute(f"DELETE FROM inari_device_binding WHERE id IN ({REPORT_BINDINGS})")
