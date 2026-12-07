---
status: accepted
---

# Remove Managed Work

Inari removes Managed Work: the path in which the Odoo server submits Device
Work to the Controller, and the Controller delivers it to an Agent. Report
Bindings, Report Sequences, Controller webhooks, and the reconciliation cursor
go with it. Controller jobs from the fleet UI use the same dispatch path and
signing key, so they go too.

Managed Work never ran in production. mze-infra keeps managed dispatch disabled
until its dispatch authority, Recovery Points, and Device Tests are complete.
It is about 8,600 lines in the Controller and Odoo, and it depends on Zenoh,
which [ADR-0046](0046-carry-the-managed-plane-over-iroh.md) removes. To keep
it, Inari must rebuild the Dispatch Envelopes, the dispatch keys, the payload
store, and the Recovery Fence on iroh, for a feature that has no user.

POS work does not change. The POS browser submits Local Device Work to the
Agent ([ADR-0047](0047-reach-the-agent-from-pos-browsers-through-an-embedded-relay.md)).
Back-office report printing (PDF reports and stock labels) leaves the product.
If it returns, it gets a new design, for example through the user's browser to
the local Agent, as Odoo's IoT box does.

These parts stay:

- The Controller as an optional fleet Client with a fleet Client Grant. It
  reads signed Agent State Envelopes for Inventory and health.
- The Odoo Inventory read over the OIDC workload interface
  ([ADR-0004](0004-use-oidc-for-the-odoo-workload.md)). Odoo pulls Inventory.
  Nothing pushes to Odoo.
- Release Sets and Decommission Runs
  ([ADR-0043](0043-use-durable-scoped-decommission-runs.md)).

The Zenoh wire changes in the same release. The Controller and the Python Agent
both drop the dispatch key, the Agent State signing key, Controller commands,
command history, and Agent State commits. Enrollment carries only the transport
identity key. Until the iroh cutover, the Controller reads Inventory and health
from Zenoh status snapshots. The deployed Agent and Controller are test
targets, so they upgrade together and keep no compatibility path.

The Python Agent keeps its report PDF and label document code, which nothing
can reach after this change, and the Device Authority purposes for them. The
cutover deletes the whole Python Agent
([ADR-0045](0045-cut-over-to-the-rust-agent-with-a-fresh-store.md)), so a
deeper removal now is work on code that goes anyway.

This supersedes ADR-0020, ADR-0028, ADR-0031, ADR-0033, ADR-0035, ADR-0036,
ADR-0039, and ADR-0041. It amends ADR-0042, which loses the Controller dispatch
and webhook signing identities; ADR-0046, which carries Agent State Envelopes
only; and ADR-0048, which loses the X-Wing envelope KEM.

The rejected alternative kept Managed Work and moved it to iroh in stage 6.
That carries the full cost above for a path that production never enabled.
