---
packages:
  group:edge:
    replay:
      - exit-prerelease(pip:inari)
      - exit-prerelease(pip:inari-brand)
      - exit-prerelease(pip:inari-print-contracts)
      - exit-prerelease(cargo:inari-device-center)
      - exit-prerelease(cargo:inari-agent-client)
      - exit-prerelease(msix:inari-device-center)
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
