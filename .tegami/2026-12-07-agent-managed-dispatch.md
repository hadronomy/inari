---
packages:
  "group:edge": patch
---

### Stop accepting commands and Managed Work from the Controller

The Agent no longer receives Controller commands, Managed Work dispatch, or
command history, and no longer sends signed Print Job observations. It still
enrolls, publishes its status and runtime events, and holds its presence on the
managed data plane. Enrollment sends only the transport identity key, so
upgrade the Controller at the same time.

A database migration drops the command and dispatch tables and deletes pending
command replies from the outbox. The local gateway status no longer reports the
last command or the last applied Controller sequence.
