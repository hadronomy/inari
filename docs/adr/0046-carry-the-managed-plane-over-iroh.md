---
status: accepted
---

# Carry the managed plane over iroh

The Controller reaches each Agent as an iroh peer. It pairs with the Agent
like any other Client and holds a fleet Client Grant. irpc carries Dispatch
Envelopes to the Agent and signed Agent State Envelopes back.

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

These controls stay above the transport:

- HPKE Dispatch Envelopes, their recipient-key rotation, and the persisted
  `(Dispatch Epoch, sequence)` check from ADR-0039. ADR-0048 changes the KEM.
- The signing identities from ADR-0042.
- Pending payloads in PostgreSQL from ADR-0028.

They protect content end to end and at rest, which a transport cannot do.

The rejected alternative kept Zenoh beside iroh. It keeps two identity
systems, a certificate authority, and a router process that the Agent does not
otherwise need.
