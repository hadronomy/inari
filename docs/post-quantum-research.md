# Post-quantum posture for the iroh design

> Supporting research. This note answers the instruction "ensure it's secure
> and uses clever but delightfully simple modern encryption (post quantum)".
> It covers the browser path in
> [browser-agent-transport-research.md](browser-agent-transport-research.md),
> [ADR-0009](adr/0009-pair-each-pos-browser-with-a-client-key.md),
> [ADR-0039](adr/0039-isolate-and-encrypt-managed-agent-delivery.md),
> [ADR-0042](adr/0042-separate-signing-identities-by-trust-boundary.md), and
> [ADR-0044](adr/0044-register-local-administrator-keys-through-the-os.md).
> It changes no runtime behavior.

**Checked:** 2026-12-06. Sources are pinned to these revisions:

| Source | Revision or URL | Date |
| --- | --- | --- |
| iroh `v1.6.0` | [`9432590`](https://github.com/n0-computer/iroh/tree/9432590936f1bb9b7ad6d3933d5584c0da1478fd) | 2026-12-02 |
| iroh `main` | [`a1947ee`](https://github.com/n0-computer/iroh/tree/a1947ee205ef9ba41233a14b01896a5a220a2cb3) | 2026-12-04 |
| irpc 1.0 | [`f62bc7b`](https://github.com/n0-computer/irpc/tree/f62bc7b7d6a7dfad3703c2b346fff55658532768) | 2026-11-20 |
| iroh-examples | [`6a8cfcd`](https://github.com/n0-computer/iroh-examples/tree/6a8cfcdccc6a633c5608cb25e776cb52fd509dd3) | 2026-06-15 |
| rustls `v/0.23.48` | [`caa8b10`](https://github.com/rustls/rustls/tree/caa8b108a545eebbb9e7425a501660f464389a82) | 2026-12-03 |
| aws-lc-rs `v1.19.0` | [`5d496f8`](https://github.com/aws/aws-lc-rs/tree/5d496f88b40f327e28315deecc1a5a1fd1e81e95) | 2026-10-28 |
| rust-hpke (`hpke` 0.15.2) | [`3f72e3d`](https://github.com/rozbb/rust-hpke/tree/3f72e3d7753a0988eb2bcd59aa332bb9909eac1f) | 2026-12-01 |
| RustCrypto/KEMs (`ml-kem` 0.3.4, `x-wing` 0.1.1) | [`e481e81`](https://github.com/RustCrypto/KEMs/tree/e481e81c1cf634b04e1ae2d1aeef20e781f42c68) | 2026-12-05 |
| RustCrypto/signatures (`ml-dsa` 0.1.2) | [`0ab1a17`](https://github.com/RustCrypto/signatures/tree/0ab1a176075a13cf04d7ca97d18893c46e6063df) | 2026-12-05 |
| libcrux (`libcrux-ml-kem` 0.0.12) | [`1d6a3dd`](https://github.com/cryspen/libcrux/tree/1d6a3ddd667d23fba8980c86a3eef177aa01e929) | 2026-12-03 |
| n0 rustls-rustcrypto PR #1 | [`49e1e87`](https://github.com/n0-computer/rustls-rustcrypto/pull/1) (open) | 2026-12-05 |
| Chromium stable | tag [`155.0.8059.86`](https://chromium.googlesource.com/chromium/src/+/refs/tags/155.0.8059.86/components/webcrypto/algorithms/ml_dsa.cc), `main` `9c310fc` | 2026-12-06 |
| Firefox `main` | [`bc2fd94`](https://github.com/mozilla-firefox/firefox/tree/bc2fd94327402b85e44e1b47866d88fd420b0b05) | 2026-12-06 |
| WebKit `main` | [`bab4320`](https://github.com/WebKit/WebKit/tree/bab43206936282791faf05a0687d29b6c27d1965) | 2026-12-06 |
| OpenBao | [`v2.7.0`](https://github.com/openbao/openbao/releases/tag/v2.7.0) | 2026-09-23 |
| Inari worktree | `c216a27` (`Cargo.toml`, `crates/inari-server`) | 2026-10-08 |
| IETF | [RFC 10024], [draft-ietf-hpke-pq-05], [draft-connolly-cfrg-xwing-kem-11], [draft-irtf-cfrg-concrete-hybrid-kems-04], [draft-ietf-tls-mlkem-11] | 2026 |
| Announcements | [iroh PQ key exchange][iroh-pq] (05-19), [iroh, the NSA and PQC][iroh-nsa] (12-03), [Mozilla][mozilla] (12-03), [Google Chrome][chrome-p256] (12-03), [Filippo Valsorda][filippo] (12-02), [CIRG][cirg] (11-30) | 2026 |

The NSA press release and advisory PDF returned HTTP 403 on 2026-12-06. Every
NSA claim below comes from the iroh, Mozilla, and Valsorda posts that quote it.

## Recommendation

**Use one hybrid key exchange, X25519MLKEM768, on every iroh connection, and
offer no classical group. Use X-Wing for HPKE envelopes. Keep Ed25519 for
online signatures. Add ML-DSA-65 next to Ed25519 only on the Device authority
trust key, because operators install it by hand and Agents verify it offline.**

- **iroh QUIC key exchange.** Every Inari endpoint gets a rustls provider whose
  only key exchange group is X25519MLKEM768. Inari ships every peer, so no peer
  needs a classical fallback, and no downgrade path exists. Cost: about 1 KiB
  more in each direction, and about 27 ms more at 100 ms RTT
  ([iroh-nsa]). Native maturity: aws-lc-rs, shipping.
- **irpc payloads.** Add nothing. irpc rides on the iroh connection and gets
  its key exchange. Cost: zero.
- **Browser binding proof.** Keep the non-exportable WebCrypto Ed25519 key from
  ADR-0009. A forged proof needs a quantum computer at attack time, and the
  proof is valid for one connection only. The browser SDK must carry the
  X25519MLKEM768 group in WASM. That group has no released crate yet (blocker).
  Cost: about 10 KB brotli of WASM ([iroh#4744] comment, unverified by us).
- **HPKE Dispatch Envelopes.** Change the KEM from DHKEM(X25519) to X-Wing
  (KEM `0x647a`). Keep HKDF-SHA256 and AES-256-GCM. Cost: the encapsulated key
  grows from 32 to 1,120 bytes, and the recipient public key from 32 to 1,216
  bytes ([draft-connolly-cfrg-xwing-kem-11]). Maturity: `hpke` 0.15.2 ships it,
  but the crates are unaudited and the KEM is still a draft.
- **Signing identities.** Keep Ed25519 for Agent State Envelopes, Dispatch
  Envelopes, webhooks, and Pairing Assertions. A verifier checks each of them
  within minutes, so harvest-now-decrypt-later does not apply. Cost: zero.
- **Device authority bundle.** Sign with Ed25519 and ML-DSA-65. The Agent
  accepts the bundle only if both signatures verify. Cost: 3,309 more bytes per
  bundle and 1,952 more bytes in the trust file ([FIPS 204]). Maturity:
  OpenBao Transit `mldsa-65` and aws-lc-rs `ML_DSA_65` both ship.
- **Local admin.** Use the same PQ-only provider on the loopback endpoint. The
  Key Registration pipe carries a public key and no secret, so it needs no
  change. Cost: zero.

| Layer | Today | Recommended | Threat addressed | Status |
| --- | --- | --- | --- | --- |
| iroh QUIC key exchange, native | X25519 (`tls-ring` default) | X25519MLKEM768 only, aws-lc-rs | Harvest now, decrypt later | Shipping (opt-in) |
| iroh QUIC key exchange, browser WASM | X25519 (ring) | X25519MLKEM768 only, ring + pure-Rust ML-KEM | Harvest now, decrypt later | Not available (PR open) |
| Embedded relay hop (`ws://`) | No TLS | No TLS. QUIC inside is end to end | None needed | Shipping |
| irpc payloads | Inherit QUIC | Inherit QUIC | Same as QUIC | Shipping |
| Browser binding proof | Ed25519 WebCrypto | Ed25519 WebCrypto | Session theft, replay | Shipping |
| Browser binding proof, PQ | None | ML-DSA-65 later, through a new pairing | Forgery with a future quantum computer | Chrome 155+ only. Firefox: not available |
| HPKE Dispatch Envelope | X25519, HKDF-SHA256, AES-256-GCM | X-Wing, HKDF-SHA256, AES-256-GCM | Harvest now, decrypt later | Draft. Crate ships |
| Online signatures (ADR-0042) | Ed25519 | Ed25519 | Forgery | Shipping |
| Device authority bundle | Ed25519 | Ed25519 and ML-DSA-65 | Forgery of a hand-installed trust key | Shipping parts |
| iroh `EndpointId` | Ed25519 | Ed25519 (n0 owns this) | Impersonation | No n0 plan |
| Local admin (ADR-0044) | X25519 over loopback | X25519MLKEM768 only | Harvest now, decrypt later | Shipping (opt-in) |

## The threat split

A key exchange protects data now against an attacker who records it and
decrypts it later with a quantum computer. That attack starts at capture time,
so key exchange needs a post-quantum part today. A signature protects
authentication. An attacker must forge it while the verifier still accepts the
key, so the attacker needs a quantum computer at attack time. n0 states this
split for iroh: "For identity store-now-decrypt-later concerns do not apply"
([iroh discussion #4532][iroh-4532]). Valsorda reads the NSA advisory as a
signal against all 256-bit elliptic curves, which includes X25519 and Ed25519
([filippo]).

The simple rule for Inari: **use a hybrid key exchange everywhere now. Add a
PQ signature only where the verifier trusts a public key for years and Inari
cannot replace that key with a normal release.** The Device authority trust key
is that case: an operator installs it by hand on each Agent Host
([device-authority-installation.md](device-authority-installation.md)).

## Findings

### 1. iroh

- n0 published "Iroh post-quantum key exchange" on 2026-05-19. iroh lets users
  opt in to X25519MLKEM768 with `tls-aws-lc-rs`. It "does not force a
  post-quantum handshake" ([iroh-pq]).
- On 2026-12-03 n0 announced that iroh will make X25519MLKEM768 "the default and
  preferred key exchange in TLS" for relays and direct connections "in the
  coming weeks". n0 public relays still use classical X25519. A 100 ms RTT
  simulation went from 107 ms to about 134 ms with no extra round trip
  ([iroh-nsa]). The 1.6.0 release post names no PQ change ([iroh-160]).
- iroh 1.6.0 does not negotiate X25519MLKEM768 by default. The default feature
  is `tls-ring` ([`iroh/Cargo.toml:150`][iroh-cargo]). `presets::N0` and
  `presets::Minimal` pick ring when both backends are on
  ([`presets.rs:61-77`][iroh-presets]). ring has no ML-KEM ([iroh-pq]).
- The provider is configurable. `Builder::crypto_provider` sets one rustls
  `CryptoProvider` for iroh connections, relay HTTPS, and pkarr HTTPS
  ([`endpoint.rs:785-803`][iroh-endpoint-cp]). `bind` passes it to both the
  QUIC TLS configs and the relay client config
  ([`endpoint.rs:237-263`][iroh-endpoint-bind]).
  `TlsConfig` builds client and server configs with `builder_with_provider`
  and TLS 1.3 only ([`tls.rs:81`, `:114`][iroh-tls]).
- iroh 1.6.0 ships two examples. `prefer-pq-key-exchange` puts X25519MLKEM768
  first and keeps classical groups. `pq-only-key-exchange` keeps only the
  hybrid group, and it "can't use n0 public relays or discovery servers"
  ([examples][iroh-ex-pq]).
- iroh exposes no negotiated group. [iroh#4195] is open. A maintainer advises
  removing classical groups when the threat model needs PQ, instead of checking
  the group at run time ([iroh#4195] comment).
- The browser build has no PQ key exchange. iroh CI builds `wasm32-unknown-unknown`
  with default features, so with ring ([`ci.yml:335-355`][iroh-ci]).
  `browser-echo` uses `tls-ring` ([browser-echo `Cargo.toml`][browser-echo]).
  aws-lc-rs lists `wasm32-unknown-emscripten` and WASI targets, but not
  `wasm32-unknown-unknown` ([platform support][awslc-platform]).
  [iroh#4744] (opened 2026-12-03) asks for a path. A maintainer answered on
  2026-12-04: "The likely path seems to be ring + RustCrypto ml-kem". A
  contributor opened [n0 rustls-rustcrypto PR #1][n0-rrc-1], which adds
  `X25519MLKEM768` behind an `ml-kem` feature. The PR reports a handshake from
  iroh 1.5 on wasm32 to an aws-lc-rs endpoint. We did not run it.
- The stock `iroh-relay` server binary hardcodes ring ([iroh#4747], open).
  Inari embeds `RelayService` in its own binaries
  ([browser research](browser-agent-transport-research.md#embedded-relay)), so
  Inari picks the relay TLS provider itself.
- Signatures in the iroh handshake do not use the provider. The verifier
  accepts only `SignatureScheme::ED25519` through `ed25519-dalek` and raw public
  keys ([`verifier.rs:20-23`, `:102-106`][iroh-verifier]).

### 2. rustls

- rustls 0.23.48 (2026-12-03) makes the aws-lc-rs provider prefer
  X25519MLKEM768 "regardless of crate features". It deprecates
  `rustls::crypto::ring::default_provider()` "because *ring* does not support
  post-quantum algorithms". It moves P-384 ahead of X25519 for classical
  exchange in both providers, after the Mozilla post ([rustls-48]).
- The aws-lc-rs default list is X25519MLKEM768, SECP384R1, X25519, SECP256R1
  ([`aws_lc_rs/mod.rs:254-259`][rustls-awslc-kx]). The ring list is SECP384R1,
  X25519, SECP256R1 ([`ring/mod.rs:178-182`][rustls-ring-kx]).
  The deprecation is at [`ring/mod.rs:32`][rustls-ring-dep].
- The hybrid group sends the ML-KEM share first, as RFC 10024 requires
  ([`aws_lc_rs/pq/mod.rs:14-26`][rustls-pq]). rustls 0.23.37 added ML-KEM-1024.
  rustls 0.23.44 enabled ML-DSA certificates by default in aws-lc-rs
  ([rustls releases][rustls-rel]). iroh uses raw Ed25519 keys, so ML-DSA
  certificates do not apply to it.
- `rustls-post-quantum` 0.2.4 is the old aws-lc-rs opt-in crate. It is
  "experimental" and 0.23.48 makes it unnecessary ([crates.io][crate-rpq]).
- A rustls key exchange group is synchronous: `SupportedKxGroup::start` and
  `ActiveKeyExchange::complete` return values, not futures
  ([`crypto/mod.rs:403`, `:474`][rustls-kx-trait]). WebCrypto returns Promises.
  **The browser WASM cannot use WebCrypto ML-KEM inside rustls.** It needs a
  pure-Rust ML-KEM.
- Pure-Rust options for `wasm32-unknown-unknown`, none audited:
  - RustCrypto `ml-kem` 0.3.4. Its README says it "has never been independently
    audited" ([ml-kem README][ml-kem-readme]). Used by n0 PR #1.
  - `libcrux-ml-kem` 0.0.12. Its portable code "is formally verified using hax
    and F*" ([libcrux-ml-kem README][libcrux-readme]). Firefox NSS vendors
    libcrux ML-KEM ([bug 1991549][bz-1991549], [bug 2060300][bz-2060300]).
  - `rustls-pure` 0.15.6, a third-party TLS 1.3 provider with X25519MLKEM768
    ([crates.io][crate-pure]). We did not review it.
  - `rustls-rustcrypto` 0.1.0-pre.0 has no ML-KEM upstream ([iroh#4744]).

### 3. Identity signatures

- n0 has no ML-DSA plan for `EndpointId`. A maintainer wrote: "The basic idea
  currently is to stay on ed25519 for identity until it is realistic that it is
  broken. At this point … a new major version would need to be released"
  ([iroh-4532]). The 2026-12-03 post says: "How and if `EndpointId`s will change
  … is not decided yet" ([iroh-nsa]).
- A third party built ML-DSA-65 endpoint identities for iroh in [iroh#4534].
  It closed unmerged on 2026-09-29. Its numbers: ML-DSA-65 signatures are 3,309
  bytes against 64, and mutual authentication at 100 ms RTT took 288 ms against
  152 ms, because the larger flight hits QUIC pacing and the anti-amplification
  limit ([iroh#4534], [noq#806]).
- **Consequence for Inari:** Inari cannot make iroh transport authentication
  post-quantum. A quantum attacker at attack time can impersonate any
  `EndpointId`. Inari accepts this and follows n0's major-version plan.
- RustCrypto crate status (crates.io, 2026-12-06):

  | Crate | Version | Audit |
  | --- | --- | --- |
  | `ml-kem` | 0.3.4 (2026-10-31) | Never independently audited ([README][ml-kem-readme]) |
  | `ml-dsa` | 0.1.2 (2026-10-31) | Never independently audited ([README][ml-dsa-readme]) |
  | `x-wing` | 0.1.1 (2026-10-01) | Never independently audited ([README][x-wing-readme]) |
  | `slh-dsa` | 0.2.0 (2026-12-03) | Not checked |

- Inari does not need RustCrypto `ml-dsa`. aws-lc-rs 1.19.0 exposes
  `signature::ML_DSA_65` and `ML_DSA_65_SIGNING` in its stable `signature`
  module ([`signature.rs:1175-1188`][awslc-mldsa]). Inari already links
  aws-lc-rs through rustls ([`Cargo.toml:81`][inari-cargo]). OpenBao 2.7.0 Transit
  signs with `mldsa-44`, `mldsa-65`, and `mldsa-87` keys ([openbao-27],
  [openbao#3909]). The Device authority signer already uses Transit
  ([device-authority-installation.md](device-authority-installation.md)).
- Standards for a hybrid format: [RFC 10073] defines composite ML-DSA for X.509.
  [RFC 9964] defines ML-DSA for JOSE and COSE. JOSE composite signatures are
  still a draft ([draft-ietf-jose-pq-composite-sigs-07]). Inari signs RFC 8785
  JSON, not X.509, so two detached signatures over the same bytes are simpler
  than a composite format.

### 4. HPKE

- X-Wing is [draft-connolly-cfrg-xwing-kem-11] (2026-09-23), an individual
  submission on the Independent stream. It is not an RFC. Encapsulation key:
  1,216 bytes. Ciphertext: 1,120 bytes. Shared secret: 32 bytes.
- [draft-ietf-hpke-pq-05] (2026-07-06, HPKE working group) registers ML-KEM-768
  as `0x0041` and MLKEM768-X25519 as `0x647a`. It states that MLKEM768-X25519
  comes from [draft-irtf-cfrg-concrete-hybrid-kems-04], which says the
  construction "is identical to the X-Wing construction". The draft is not in
  IESG review.
- The HPKE rewrite [draft-ietf-hpke-hpke-06] is in the RFC Editor queue. No PQ
  HPKE RFC exists on 2026-12-06 ([datatracker][dt-hpke]).
- `hpke` (rozbb) 0.14.0 added `XWing`, pure ML-KEM, and MLKEM-NISTP KEMs. 0.15.2
  added `XWingRejectNonContrib`, which rejects an all-zero X25519 share
  ([CHANGELOG][hpke-changelog]). `XWing` uses KEM ID `0x647a`
  ([`xwing.rs:168`][hpke-xwing]). Feature `mlkem` pulls `ml-kem` and `x-wing`
  ([`Cargo.toml:20`][hpke-cargo]). "nobody has performed a paid audit of this
  crate" ([README][hpke-readme]).
- `hpke` documents that CFRG will pick one all-zero behavior for the X-Wing
  RFC, and that `XWing` will change to match it
  ([`xwing.rs:280-297`][hpke-xwing-nc]). The X-Wing draft-11 text has no rule on
  this ([draft-connolly-cfrg-xwing-kem-11]). The final choice is unverified.
- `hpke-rs` 0.8.1 also has X-Wing ([`types.rs:51`][hpkers-types]). It adds
  nothing over the crate that Inari already uses.
- **Recommendation for ADR-0039:** keep RFC 9180 Base mode, HKDF-SHA256, and
  AES-256-GCM, and change only the KEM to `XWingRejectNonContrib`. Inari owns
  both the sender (Controller) and the recipient (Agent). The 30-day key
  rotation stays: an X-Wing private key is a 32-byte seed, as X25519 is.
  Today the Controller calls `setup_sender::<AesGcm256, HkdfSha256,
  X25519HkdfSha256>` ([`dispatch.rs:224-228`][inari-dispatch]) with `hpke`
  0.14.0 and features `aes, alloc, getrandom, x25519` ([`Cargo.toml:53`][inari-cargo]).

### 5. Browser

- Chrome ships ML-KEM-768/1024, ML-DSA-44/65/87, X-Wing, and ChaCha20-Poly1305
  in WebCrypto from Chrome 155 ([chromestatus 5198951632470016][cs-pqc]).
  The Blink feature `WebCryptoPQC` is an origin trial at tag `154.0.8037.100`
  and `status: "stable"` at tag `155.0.8059.86` (checked in
  `runtime_enabled_features.json5`). Chrome 155 reached stable on 2026-10-06
  ([chromiumdash][cd-155]). Current stable is 159.
- Edge uses the same Blink feature. We did not check Edge release notes
  (unverified).
- A non-exportable ML-DSA key can sign in Chrome. `GenerateKey` passes the
  caller's `extractable` flag to the private key
  ([`ml_dsa.cc:115-126`][cr-mldsa]). `Sign` accepts an optional FIPS 204 context
  string ([`ml_dsa.cc:71-80`, `:195-230`][cr-mldsa]). Keys clone through
  `DeserializeKeyForClone`, so IndexedDB can store them ([`ml_dsa.cc:533`][cr-mldsa]).
- Firefox ships no ML-DSA in WebCrypto: [bug 2084912] is `NEW`. ML-KEM in
  WebCrypto sits behind `dom.webcrypto.encapsulation.enabled`, which is on in
  Nightly only ([`StaticPrefList.yaml:6315`][ff-pref]).
- WebKit has no ML-KEM or ML-DSA in `Source/WebCore/crypto/algorithms`
  ([WebKit tree][wk-algos]). Safari is blocked on the direct path anyway
  ([browser research](browser-agent-transport-research.md#recommendation)).
- Ed25519 WebCrypto ships in Chrome 137 ([chromestatus 4913922408710144][cs-ed]),
  Firefox 130, and Safari (same entry). This covers every browser cell of the
  direct path.
- The WICG spec "Modern Algorithms in the Web Cryptography API" is a Draft
  Community Group Report dated 2026-10-23 ([wicg]). X-Wing was not yet in it
  when Chrome filed its intent to ship (blink-dev, 2026-09-02).
- **Simplest posture:** keep the Ed25519 WebCrypto key. A hybrid proof would
  work in Chrome and Edge only, and it would split the pairing format by
  browser. The binding label already carries a version
  (`inari-client-binding-v1`), so ML-DSA can arrive later as a new pairing.
- The browser iroh gets PQ key exchange only from its rustls provider. Chrome's
  own TLS stack does not help, because the relay hop is plain `ws://` and the
  QUIC handshake runs inside WASM.

### 6. Announcements in 2026 that change the picture

- **NSA, 2026-12-02.** "Immediate Actions to Push Toward Post-Quantum" advises
  an immediate move. It lists EdDSA and curves below P-384 as not approved in
  CNSA 2.0 or 1.0, and points to RFC 10024 for hybrid TLS ([iroh-nsa],
  [filippo]). Primary text unverified (HTTP 403).
- **Anthropic lattice result and CIRG, 2026-11-30.** A quantum quasi-polynomial
  attack on some module-lattice problems. CIRG says it falls "far short of
  compromising the current NIST standards". CIRG encourages "hybrids that
  combine schemes based on different mathematical foundations" ([cirg]). This
  supports hybrid over ML-KEM-only.
- **Mozilla, 2026-12-03.** Firefox "will continue to prefer X25519MLKEM768
  where possible" and promotes P-384 ahead of X25519 where hybrid PQ is
  unavailable ([mozilla]).
- **Google Chrome, 2026-12-03.** Chrome stops trusting ECDSA P-256 CA keys on
  2027-03-15 and asks operators "to adopt hybrid ML-KEM key agreement
  (X25519MLKEM768)" ([chrome-p256]). This affects web PKI only. Inari uses no
  certificate on the browser path.
- **IETF.** [RFC 10024] (August 2026) defines X25519MLKEM768 (`0x11EC`),
  SecP256r1MLKEM768, and SecP384r1MLKEM1024. ML-KEM-only TLS
  ([draft-ietf-tls-mlkem-11]) is in the RFC Editor queue.
- **NIST.** FIPS 203 and 204 are unchanged since August 2024 ([FIPS 203],
  [FIPS 204]). We found no primary source for a final FIPS 206 (unverified).
- **CNSA 2.0** requires ML-KEM-1024 and ML-DSA-87 for national security systems
  ([iroh-nsa] links the FAQ, HTTP 403). Inari is not a national security
  system. X25519MLKEM768 follows RFC 10024, which the advisory cites.

## What Inari must configure or pin

1. **One provider function per target.** Never use `presets::N0` or
   `presets::Minimal`: they pick ring when any dependency enables `tls-ring`
   ([`presets.rs:61-77`][iroh-presets]). Start from `presets::Empty`, which sets
   nothing ([`presets.rs:26-37`][iroh-presets]).

   ```rust
   // Native: Agent, Controller, Device Center, CLI, native messaging host.
   pub fn crypto_provider() -> Arc<CryptoProvider> {
       use rustls::crypto::aws_lc_rs::{self, kx_group};
       // Inari ships every peer, so a classical group would only add a
       // downgrade path. Relay and pkarr HTTPS share this provider.
       Arc::new(CryptoProvider {
           kx_groups: vec![kx_group::X25519MLKEM768],
           ..aws_lc_rs::default_provider()
       })
   }

   let endpoint = Endpoint::builder(presets::Empty)
       .crypto_provider(crypto_provider())
       .secret_key(agent_key)
       .alpns(vec![ALPN.to_vec()])
       .bind()
       .await?;
   ```

   ```rust
   // Browser SDK, wasm32-unknown-unknown.
   pub fn crypto_provider() -> Arc<CryptoProvider> {
       // ring supplies AES-GCM, HKDF and X25519. It has no ML-KEM, so the
       // hybrid group comes from a pure-Rust crate (see open questions).
       #[allow(deprecated)]
       let ring = rustls::crypto::ring::default_provider();
       Arc::new(CryptoProvider { kx_groups: vec![HYBRID_X25519MLKEM768], ..ring })
   }
   ```

2. **Cargo features.**
   - Native: `iroh = { version = "1.6", default-features = false, features =
     ["tls-aws-lc-rs", ...] }`. Pin `rustls >= 0.23.48` so the provider and the
     deprecation agree ([rustls-48]). irpc depends on iroh with
     `default-features = false` ([irpc `Cargo.toml:174`][irpc-cargo]), so it
     does not pull ring.
   - Browser SDK: `iroh` with `tls-ring` and the chosen ML-KEM crate. Gate
     aws-lc-rs out of the `wasm32` target.
   - HPKE: `hpke = { version = "=0.15.2", default-features = false, features =
     ["aes", "alloc", "getrandom", "hkdfsha2", "mlkem"] }`. Remove `x25519`.
     Pin the exact version until the X-Wing RFC fixes the all-zero rule.
3. **Embedded relays.** The Agent browser relay uses `RelayConfig.tls = None`
   ([browser research](browser-agent-transport-research.md#embedded-relay)), so
   it has no TLS. Any Inari relay that serves HTTPS must build its
   `rustls::ServerConfig` with the same aws-lc-rs provider. Do not ship the
   stock `iroh-relay` binary until [iroh#4747] lands.
4. **Binding proof.** No change from the browser research. Derive `K` with
   `Connection::export_keying_material`
   ([`connection.rs:1115`][iroh-exporter]) and sign it with the Ed25519 WebCrypto
   key. The hybrid key exchange makes `K` secret against a recording attacker.
5. **0-RTT.** iroh enables client early data and sets
   `max_early_data_size = u32::MAX` ([`tls.rs:89`, `:125`][iroh-tls]). The
   Agent must reject `Bind` and pairing methods on 0-RTT data, because 0-RTT
   can replay.
6. **Device authority bundle.** Add a second OpenBao Transit key of type
   `mldsa-65` beside the Ed25519 `authority_revision` key. The trust file holds
   both public keys as one key record with one purpose (ADR-0042). The Agent
   verifies Ed25519 with `ed25519-dalek` and ML-DSA-65 with aws-lc-rs
   `signature::ML_DSA_65`, over the same RFC 8785 bytes. It rejects the bundle
   unless both verify.
7. **Dispatch Envelope.** Replace `X25519HkdfSha256` with
   `XWingRejectNonContrib` in `dispatch.rs` and its tests
   ([`dispatch.rs:9`, `:286`][inari-dispatch]). Delete the X25519 KEM path; no
   compatibility layer.

## Gaps and risks

- **No released crate gives X25519MLKEM768 on `wasm32-unknown-unknown`.** This
  blocks the PQ-only browser endpoint. n0 PR #1 and the libcrux variant are
  unmerged and unaudited ([iroh#4744], [n0-rrc-1]).
- **Unaudited PQ code.** `ml-kem`, `x-wing`, and `hpke` have no independent
  audit. The hybrid limits the damage: X25519 still protects against a
  classical attacker if the ML-KEM half has a bug ([iroh-pq], [RFC 10024]).
- **Two-packet ClientHello.** The hybrid share makes the ClientHello span two
  QUIC Initials. noq sends no `CONNECTION_CLOSE` when it rejects such a hello,
  for example on an ALPN mismatch, and the client waits for its idle timeout
  ([noq#892], open). Keep one ALPN per connection and test the rejection path.
- **Shared provider.** iroh uses one provider for QUIC, relay HTTPS, and pkarr
  HTTPS ([`endpoint.rs:785-803`][iroh-endpoint-cp]). A PQ-only endpoint cannot
  reach n0 public relays or n0 discovery until n0 upgrades them ([iroh-nsa]).
- **No negotiated-group API.** Inari cannot log the group ([iroh#4195]). The
  PQ-only list makes this check unnecessary.
- **Transport authentication stays Ed25519.** n0 has no decided PQ
  `EndpointId` ([iroh-nsa], [iroh-4532]).
- **X-Wing wire format.** The all-zero rule can change before the RFC
  ([`xwing.rs:280-297`][hpke-xwing-nc]). A Controller and an Agent with
  different `hpke` versions could disagree on rare ciphertexts.
- **Envelope and key size.** X-Wing adds 1,088 bytes per Dispatch Envelope and
  1,184 bytes per published recipient key. ML-DSA-65 adds 3,309 bytes per
  Device authority bundle, far below the 4 MiB signing input limit
  ([device-authority-installation.md](device-authority-installation.md)).
- **Recovery Points and Compliance Exports.** Verifiers check these years after
  signing. ADR-0040 signs Recovery Points with Ed25519 in Google Cloud KMS. We
  did not check Cloud KMS ML-DSA support (unverified).

## Open questions for the prototype

1. Which ML-KEM crate does the browser SDK use: RustCrypto `ml-kem` (n0's
   stated direction) or `libcrux-ml-kem` (formally verified, used by Firefox)?
   Measure the WASM size of each in the Inari module.
2. Does the browser SDK with the hybrid group complete a handshake with a
   PQ-only aws-lc-rs Agent through the embedded `ws://` relay, in Chrome, Edge,
   and Firefox?
3. Does a PQ-only Agent fail closed against a browser that offers only X25519,
   and how long does the client wait (see [noq#892])?
4. Which relays does the managed plane use? If Inari runs them, confirm the
   relay HTTPS uses the aws-lc-rs provider. If it uses n0 relays, PQ-only
   breaks until n0 upgrades them.
5. What is the handshake time on the POS LAN with the larger first flight?
   n0 measured +27 ms at 100 ms RTT ([iroh-nsa]).
6. Does iroh 1.6 accept a ring-based provider with a foreign
   `SupportedKxGroup` and no deprecation error under Inari's lint settings?
7. Which all-zero rule does the X-Wing RFC pick? Re-pin `hpke` when it lands.
8. Do Compliance Exports and Recovery Points need the same hybrid rule as the
   Device authority bundle? Does Google Cloud KMS sign with ML-DSA-65?
9. Does OpenBao Transit `mldsa-65` accept a FIPS 204 context string, so the
   purpose label can go into the context instead of the message?
10. When n0 ships its default PQ change, does iroh keep honoring an explicit
    `crypto_provider`, and does the change touch Inari's provider function?

[RFC 10024]: https://datatracker.ietf.org/doc/rfc10024/
[RFC 10073]: https://datatracker.ietf.org/doc/rfc10073/
[RFC 9964]: https://datatracker.ietf.org/doc/rfc9964/
[FIPS 203]: https://doi.org/10.6028/NIST.FIPS.203
[FIPS 204]: https://doi.org/10.6028/NIST.FIPS.204
[draft-ietf-hpke-pq-05]: https://datatracker.ietf.org/doc/draft-ietf-hpke-pq/05/
[draft-ietf-hpke-hpke-06]: https://datatracker.ietf.org/doc/draft-ietf-hpke-hpke/06/
[dt-hpke]: https://datatracker.ietf.org/wg/hpke/documents/
[draft-connolly-cfrg-xwing-kem-11]: https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/11/
[draft-irtf-cfrg-concrete-hybrid-kems-04]: https://datatracker.ietf.org/doc/draft-irtf-cfrg-concrete-hybrid-kems/04/
[draft-ietf-tls-mlkem-11]: https://datatracker.ietf.org/doc/draft-ietf-tls-mlkem/11/
[draft-ietf-jose-pq-composite-sigs-07]: https://datatracker.ietf.org/doc/draft-ietf-jose-pq-composite-sigs/07/
[iroh-pq]: https://www.iroh.computer/blog/iroh-post-quantum-handshakes
[iroh-nsa]: https://www.iroh.computer/blog/iroh-the-nsa-and-pqc
[iroh-160]: https://www.iroh.computer/blog/iroh-1-6-0
[mozilla]: https://blog.mozilla.org/en/mozilla/post-quantum-transition/
[chrome-p256]: https://blog.google/security/keeping-https-connections-safe-in-chrome/
[filippo]: https://words.filippo.io/nsa-advisory/
[cirg]: https://cirg.org/statements/1/
[iroh-4532]: https://github.com/n0-computer/iroh/discussions/4532
[iroh#4195]: https://github.com/n0-computer/iroh/issues/4195
[iroh#4534]: https://github.com/n0-computer/iroh/pull/4534
[iroh#4744]: https://github.com/n0-computer/iroh/issues/4744
[iroh#4747]: https://github.com/n0-computer/iroh/issues/4747
[noq#806]: https://github.com/n0-computer/noq/issues/806
[noq#892]: https://github.com/n0-computer/noq/issues/892
[n0-rrc-1]: https://github.com/n0-computer/rustls-rustcrypto/pull/1
[iroh-cargo]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/Cargo.toml#L150-L162
[iroh-presets]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint/presets.rs#L26-L77
[iroh-endpoint-cp]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint.rs#L785-L803
[iroh-endpoint-bind]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint.rs#L237-L263
[iroh-tls]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/tls.rs#L75-L130
[iroh-verifier]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/tls/verifier.rs#L18-L106
[iroh-exporter]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint/connection.rs#L1115
[iroh-ex-pq]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/examples/pq-only-key-exchange.rs#L1-L20
[iroh-ci]: https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/.github/workflows/ci.yml#L302-L355
[browser-echo]: https://github.com/n0-computer/iroh-examples/blob/6a8cfcdccc6a633c5608cb25e776cb52fd509dd3/browser-echo/Cargo.toml
[irpc-cargo]: https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/Cargo.toml#L174
[rustls-48]: https://github.com/rustls/rustls/releases/tag/v%2F0.23.48
[rustls-rel]: https://github.com/rustls/rustls/releases
[rustls-awslc-kx]: https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/crypto/aws_lc_rs/mod.rs#L254-L259
[rustls-ring-kx]: https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/crypto/ring/mod.rs#L178-L182
[rustls-ring-dep]: https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/crypto/ring/mod.rs#L32
[rustls-pq]: https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/crypto/aws_lc_rs/pq/mod.rs#L14-L26
[rustls-kx-trait]: https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/crypto/mod.rs#L393-L474
[crate-rpq]: https://crates.io/crates/rustls-post-quantum
[crate-pure]: https://crates.io/crates/rustls-pure
[awslc-platform]: https://github.com/aws/aws-lc-rs/blob/5d496f88b40f327e28315deecc1a5a1fd1e81e95/book/src/platform_support.md
[awslc-mldsa]: https://github.com/aws/aws-lc-rs/blob/5d496f88b40f327e28315deecc1a5a1fd1e81e95/aws-lc-rs/src/signature.rs#L1175-L1188
[ml-kem-readme]: https://github.com/RustCrypto/KEMs/blob/e481e81c1cf634b04e1ae2d1aeef20e781f42c68/ml-kem/README.md
[x-wing-readme]: https://github.com/RustCrypto/KEMs/blob/e481e81c1cf634b04e1ae2d1aeef20e781f42c68/x-wing/README.md
[ml-dsa-readme]: https://github.com/RustCrypto/signatures/blob/0ab1a176075a13cf04d7ca97d18893c46e6063df/ml-dsa/README.md
[libcrux-readme]: https://github.com/cryspen/libcrux/blob/1d6a3ddd667d23fba8980c86a3eef177aa01e929/libcrux-ml-kem/README.md
[hpkers-types]: https://github.com/cryspen/libcrux/blob/1d6a3ddd667d23fba8980c86a3eef177aa01e929/crates/protocols/hpke/traits/src/types.rs#L51
[hpke-changelog]: https://github.com/rozbb/rust-hpke/blob/3f72e3d7753a0988eb2bcd59aa332bb9909eac1f/CHANGELOG.md
[hpke-readme]: https://github.com/rozbb/rust-hpke/blob/3f72e3d7753a0988eb2bcd59aa332bb9909eac1f/README.md#audit-history
[hpke-cargo]: https://github.com/rozbb/rust-hpke/blob/3f72e3d7753a0988eb2bcd59aa332bb9909eac1f/Cargo.toml#L16-L30
[hpke-xwing]: https://github.com/rozbb/rust-hpke/blob/3f72e3d7753a0988eb2bcd59aa332bb9909eac1f/src/kem/xwing.rs#L168
[hpke-xwing-nc]: https://github.com/rozbb/rust-hpke/blob/3f72e3d7753a0988eb2bcd59aa332bb9909eac1f/src/kem/xwing.rs#L280-L297
[openbao-27]: https://github.com/openbao/openbao/releases/tag/v2.7.0
[openbao#3909]: https://github.com/openbao/openbao/pull/3909
[cs-pqc]: https://chromestatus.com/feature/5198951632470016
[cs-ed]: https://chromestatus.com/feature/4913922408710144
[cd-155]: https://chromiumdash.appspot.com/schedule
[cr-mldsa]: https://chromium.googlesource.com/chromium/src/+/refs/tags/155.0.8059.86/components/webcrypto/algorithms/ml_dsa.cc
[wicg]: https://wicg.github.io/webcrypto-modern-algos/
[bug 2084912]: https://bugzilla.mozilla.org/show_bug.cgi?id=2084912
[bz-1991549]: https://bugzilla.mozilla.org/show_bug.cgi?id=1991549
[bz-2060300]: https://bugzilla.mozilla.org/show_bug.cgi?id=2060300
[ff-pref]: https://github.com/mozilla-firefox/firefox/blob/bc2fd94327402b85e44e1b47866d88fd420b0b05/modules/libpref/init/StaticPrefList.yaml#L6314-L6318
[wk-algos]: https://github.com/WebKit/WebKit/tree/bab43206936282791faf05a0687d29b6c27d1965/Source/WebCore/crypto/algorithms
[inari-cargo]: ../Cargo.toml
[inari-dispatch]: ../crates/inari-server/src/managed_gateway/dispatch.rs
