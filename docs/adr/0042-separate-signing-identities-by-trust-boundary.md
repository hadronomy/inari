---
status: superseded
superseded_by: ["0055"]
amended_by: ["0048", "0050"]
---

# Separate signing identities by trust boundary

The system uses separate Ed25519 signing identities for each Agent's State
Envelopes, each company's Pairing Assertions, each database's Compliance
Exports, and each Controller environment's Recovery Points.
[ADR-0050](0050-remove-managed-work.md) removes the Controller dispatch and
webhook identities with Managed Work.

Agent State Envelopes use compact JWS over RFC 8785 canonical JSON.

Each key record has one immutable purpose. The Controller exposes separate JWK
sets at purpose-specific Interface endpoints. A public-key fingerprint cannot
appear in more than one purpose set. Each verifier rejects a key from another
set or purpose before it checks the signature.

No signing identity crosses these trust boundaries. This rule prevents a key
that one verifier trusts from authorizing a different protocol or authority.
