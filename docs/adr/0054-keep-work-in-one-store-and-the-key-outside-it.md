---
status: accepted
---

# Keep work in one store and the key outside it

One SQLite transaction accepts Device Work together with its raster. The
transaction that ends the work deletes the raster. The store therefore has no
spool folder, manifest, reservation, or orphan file. Fixed limits bound one
raster and the queue of each Device.

The Agent key lives in its own file, protected by DPAPI for the service account
and by an access list. The Agent has no backup feature. It holds a few grants and
recent work, and one new invitation replaces them. If the key file or the
database is missing or damaged, the Agent sets the old files aside and starts with
a new key and an empty store. Unfinished work then ends as Outcome Unknown at the Client.

The operating system encrypts the disk. Setup reports when BitLocker is off.

This supersedes ADR-0038. It amends ADR-0006, which loses the key for each job.

The cost: a lost store means that every application connects again. An
administrator can also put older files back on the same host, but that person
controls the Agent in any case. The rejected alternatives were a TPM
anchor, because Tailscale found that TPMs fail for harmless reasons and turned
theirs off by default; and encryption inside the database, because the key would
sit beside the data under the same account.
