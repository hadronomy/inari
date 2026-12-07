def migrate(cr, _version):
    # An upgrade removes these models from the registry but keeps their tables
    # and columns. The report binding table still holds a RESTRICT foreign key
    # on Binding Revisions, so the leftovers go here.
    cr.execute("""
        DROP TABLE IF EXISTS
            inari_report_sequence_document,
            inari_report_sequence,
            inari_report_binding,
            inari_managed_work,
            inari_webhook_delivery,
            inari_reconciliation_cursor
        CASCADE
    """)
    cr.execute("ALTER TABLE inari_print_intent DROP COLUMN IF EXISTS managed_work_id")
    cr.execute("ALTER TABLE inari_print_audit DROP COLUMN IF EXISTS managed_work_id")
