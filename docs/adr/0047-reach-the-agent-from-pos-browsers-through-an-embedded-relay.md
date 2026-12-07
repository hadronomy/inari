---
status: accepted
---

# Reach the Agent from POS browsers through an embedded relay

The Agent embeds an iroh relay and serves it over plain `ws://` on loopback or
the LAN. The POS page runs the Rust SDK compiled to WebAssembly. The SDK dials
the Agent `EndpointId` from the Device Binding through that relay. iroh QUIC
authenticates the Agent end to end, so the path needs no certificate, no local
certificate authority, and no internet access.

The Device Binding names the relay by an IP literal in a local range or by a
`.local` name. Chromium lets an HTTPS page open `ws://` only when the URL itself
shows a local address, and it decides before DNS resolution. A DNS name such as
`inari-host.example.com` is blocked as mixed content.

The Agent runs a second, relay-only endpoint for browsers. The main endpoint
keeps managed relays, direct paths, and address lookup for native Clients.
Both endpoints call the same Authority.

The browser iroh key lasts one page session. The durable identity stays the
non-exportable WebCrypto Ed25519 key from ADR-0009. On each connection, both
peers derive a keying-material export from the TLS session. The browser signs
it with the durable key in a `Bind` request. The Agent accepts the bind only
when the signature matches the Client Pairing, the relay recorded the paired
`Origin` for the session key, the only path is the embedded relay, and the
Client Grant is active within the ADR-0014 limits. The Agent rejects `Bind` and
pairing methods sent as 0-RTT data.

Pairing keeps the ADR-0009 roles: the Pairing Assertion, Device Center approval
with OS authentication, the ten-minute expiry, the exact origin, and the
content security policy. The three-word phrase derives from the keying-material
export, so both screens show the same connection.

The binding proof replaces access tokens, DPoP, nonces, the `jti` replay cache,
the `htu` and `Host` rules, and the clock-offset retry. irpc streams and typed
errors replace SSE, multipart bodies, RFC 9457 Problem Details, and OpenAPI in
the deep POS module. The deep module, the Transport Leader Lease, and Job
Reconciliation stay.

| Agent shape | Chrome and Edge | Firefox | Safari |
| --- | --- | --- | --- |
| Workstation Agent on loopback | Supported | Supported | Blocked |
| Shared Agent Host on the LAN | Supported | Blocked | Blocked |

Chrome and Edge ask for the Local Network Access permission, or read its
enterprise policy, only when the POS page loads from a more public address than
the Agent. A POS page served from a private address reaches a LAN or NetBird
Agent with no prompt. A force-installed browser extension with `inari` as its native
messaging host covers the blocked cells. Inari adds it only when a customer
needs one of them.

The page or a dedicated worker owns the connection. A service worker cannot,
because Local Network Access rejects its requests.

The path ships when a released crate gives the WebAssembly SDK the hybrid key
exchange that ADR-0048 requires. The Agent offers no classical fallback in the
meantime.

The rejected alternatives were trusted local HTTPS, which needs a local
certificate authority and certificate renewal; a route through the Odoo
server, which fails when the WAN is down; WebTransport with certificate hashes,
which needs a second QUIC stack; WebRTC, which needs offline signaling; and a
public DNS name, which needs DNS and online renewal.
