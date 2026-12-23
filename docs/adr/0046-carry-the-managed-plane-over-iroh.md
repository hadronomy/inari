---
status: accepted
amended_by: ["0050", "0052"]
---

# Carry the managed plane over iroh

The Controller reaches each Agent as an iroh peer. It pairs with the Agent
like any other Client and holds a fleet Client Grant. irpc carries signed
Agent State Envelopes from the Agent to the Controller.

An invitation ticket starts the pairing. An Agent Administrator approves it on
the Agent. The Agent then stores the Controller `EndpointId` with its Client
Grant in the Authority.

The Agent `EndpointId` replaces the certificate URI SAN. The Authority check
on each connection and each request replaces the router ACL. Revocation closes
the Controller's connections and rejects its next request.

The redesign removes Zenoh, the supervised router, `inari-router`, step-ca,
HTTPS enrollment, and the vendored Zenoh transport patch. The Release Set no
longer contains Zenoh. Managed production no longer requires three Zenoh
routers. Relay ownership and availability remain an open decision.

The signing identities from ADR-0042 stay above the transport. They let a
verifier check a stored Agent State Envelope, which a transport cannot do.
[ADR-0050](0050-remove-managed-work.md) removes Managed Work, so the
Controller sends no Dispatch Envelopes.

The rejected alternative kept Zenoh beside iroh. It keeps two identity
systems, a certificate authority, and a router process that the Agent does not
otherwise need.
