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

### Remove back-office report printing and Managed Work from Odoo

The Inari Devices addon no longer prints Odoo reports or stock labels through
the Controller. Report Bindings, Report Sequences, the Managed Work list,
webhook deliveries, and the reconciliation cursor are gone. The addon upgrade
drops their tables. It also deletes Device Bindings for report PDFs, stock
labels, or a whole Site, with their revisions, Device Test Results, report Print
Intents, and their audit records and recovery tasks.

POS receipts, preparation tickets, the cash drawer, the scale, the scanner,
Device Tests, and browser pairing do not change. Inventory synchronization still
reads Sites, Agents, and Devices from the Controller.
