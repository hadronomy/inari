---
status: accepted
---

# Use hybrid post-quantum key exchange

Every iroh endpoint offers one key exchange group: X25519MLKEM768. This covers
the Agent, the Controller, Device Center, the CLI, the native messaging host,
the browser SDK, and the HTTPS of any relay that Inari runs. Inari ships every
peer, so a classical group adds only a downgrade path.

Native endpoints start from `presets::Empty` and set one aws-lc-rs provider
through `Builder::crypto_provider`. The `N0` and `Minimal` presets pick ring,
which has no ML-KEM. The browser SDK is a TLS client only. The `sdk` crate
implements X25519MLKEM768 as a rustls `SupportedKxGroup` from `libcrux-ml-kem`
and `x25519-dalek`, on top of the ring provider. Tests run the handshake
against the aws-lc-rs group of the Agent. The crate deletes its group when a
released rustls provider builds for `wasm32-unknown-unknown` with
X25519MLKEM768.

HPKE Dispatch Envelopes use the X-Wing KEM with HKDF-SHA256 and AES-256-GCM.
The `hpke` crate is pinned to an exact version until the X-Wing RFC fixes its
rules. Recipient keys rotate as before. The X25519 KEM path is deleted.

The Device authority bundle carries an Ed25519 signature and an ML-DSA-65
signature over the same RFC 8785 bytes. OpenBao Transit holds both keys. The
Agent accepts the bundle only when both signatures verify. The trust file holds
both public keys as one key record with one purpose.

Online signatures stay Ed25519: Agent State Envelopes, Dispatch Envelopes,
webhooks, Pairing Assertions, and the browser binding proof. A verifier checks
each of them within minutes, so a forger needs a quantum computer at attack
time. iroh `EndpointId`s stay Ed25519 until n0 provides another identity.

The rule is simple. Key exchange is hybrid everywhere now, because a recorded
session can be decrypted later. A signature is hybrid only where a verifier
trusts a key for years and a normal release cannot replace it.

The cost is about 1 KiB more in each handshake direction, 1,088 more bytes in
each Dispatch Envelope, and 3,309 more bytes in each authority bundle. The
ML-KEM, X-Wing, and `hpke` crates have no independent audit, and X-Wing is a
draft. The X25519 half keeps the classical guarantee if the ML-KEM half fails.

The rejected alternatives were a classical fallback on the browser endpoint,
which leaves those sessions open to later decryption; and hybrid signatures on
every message, which add a second signature to every hot path for no
recording-attack benefit.
