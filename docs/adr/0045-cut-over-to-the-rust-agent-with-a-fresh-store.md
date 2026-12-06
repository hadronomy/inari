---
status: accepted
---

# Cut over to the Rust Agent with a fresh store

The Rust Agent starts with an empty store. No code imports Python Agent data.

The cutover runs inside a POS Drain. Before the Python Agent stops, every
accepted Device Work item reaches a terminal state or Outcome Unknown, and Job
Reconciliation records the result in Odoo. The Device Spool is then purged.

The Rust Agent creates a new Agent identity on first start. The operator
reinstalls the signed authority bundle. Device Bindings receive new immutable
revisions that name the new Agent identity. POS browsers, Device Center, and the
Controller pair again.

Print Audit Records and Projections in Odoo keep the history. The Agent keeps no
history from before the cutover. Compliance Exports taken before the cutover stay
valid.

The rejected alternative was an import of the SQLAlchemy store. It needs a
migration path for every Alembic revision in the field and a second schema
owner during the port. Pairing again costs one approval for each Client, which
the POS Drain window already covers.
