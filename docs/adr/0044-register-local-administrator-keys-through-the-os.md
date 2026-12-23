---
status: accepted
---

# Register local administrator keys through the OS

Device Center administers the local Agent in two steps. First, Key
Registration binds the Device Center transport key to an Agent Administrator.
Then every administrative call uses irpc over a loopback iroh endpoint.

Key Registration uses one local channel with operating-system peer checks.
Windows uses a named pipe with an explicit DACL, an owner pinned to the
Agent's own service SID (`NT SERVICE\InariAgent`), remote-client rejection, and
first-instance protection. The Agent keeps running as LocalService, so no other
LocalService process can own the pipe. The packaged service already runs with
an unrestricted service SID, so this needs no package change. The Agent
admits the client by its MSIX package identity. Linux uses a Unix socket in an
Agent-owned directory with group-only access, and checks the client binary
through `SO_PEERPIDFD`. macOS uses a Unix socket in a protected directory and
the effective peer user.

The channel carries one request: register this key for this OS principal. It
carries no administrative method. The Agent stores the registration in its
Authority, beside Client Pairings and Client Grants.

The loopback endpoint binds a loopback address and uses no relay and no address
lookup. Any local process can reach its port, so the registered key is the
admission proof. The Authority checks the key on each connection and each
request. Revocation closes open connections.

A process that can read the Device Center private key acts as that
administrator. Firezone states the same limit for malware under the user's own
account.

The CLI shares the `inari` executable with the service. A binary-path or
package-identity check cannot tell them apart, so the CLI needs its own
admission rule before it can administer the Agent.
[ADR-0051](0051-admit-the-cli-by-elevation-for-one-connection.md) defines it.

The rejected alternatives were Tonic and Protobuf over the same local channel,
and an administrative protocol on the local channel itself. Both add a second
protocol stack beside iroh and irpc. The local channel stays small because it
has one job.
