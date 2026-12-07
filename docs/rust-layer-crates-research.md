# Crates and patterns per layer for the Rust Agent

> Supporting research. The [connectivity reference](connectivity/README.md),
> [implementation stages](connectivity/implementation.md),
> [Rust craft standard](connectivity/rust-craft.md), and ADR-0044 to ADR-0048
> set the stack. This note does not repeat them. It records which crate,
> version, and pattern to use inside each planned layer, with evidence from
> source code at pinned commits.

Checked 2026-12-07. Source inspection and registry metadata only. I did not
build or run any project. Paths in links are relative to the repository root
of each project.

## Summary

1. **irpc 1.0 has a fixed 16 MiB message limit.** `MAX_MESSAGE_SIZE` is a
   `pub const`, and no builder changes it. Inari cannot set "its own message
   limit far below 16 MiB" inside irpc. Inari must bound memory with
   connection admission, a low QUIC stream count, and bounded types that
   reject long collections at decode.
2. **Admit connections in an `EndpointHooks::after_handshake` hook, authorize
   requests in `Authorized<T>`.** The hook rejects an unknown `EndpointId`
   before any ALPN handler runs. The request wrapper forces a decision per
   variant.
3. **iroh 1.6.0 and its siblings are five days old today.** They were
   published on 2026-12-02. The 7-day cooldown clears them on 2026-12-09.
   `rustls` 0.23.48 (2026-12-03) clears on 2026-12-10, and `jiff` 1.1.0
   (2026-12-02) on 2026-12-09.
4. **The sans-IO shape is settled across four projects.** Input methods take
   `now`. Output methods are `poll_*` and return `None` when the queue is
   empty. One `poll_timeout` gives the next deadline.
5. **Use `rusqlite` 0.43 with `bundled`, `rusqlite_migration` on
   `user_version`, `STRICT` tables, and WAL with `synchronous=FULL`.** One thread
   owns the connection. LazyFS tests the power-loss contract.
6. **Copy the Codex CLI sandbox mechanisms, with a tighter policy.** Codex
   is the one production Rust project with a maintained sandbox on all three
   systems: seccomp and bubblewrap on Linux, Seatbelt on macOS, and a
   restricted token on Windows, behind a re-exec of one binary. Inari's
   Driver uses only brokered handles, so it can deny every path with
   Landlock and drop bubblewrap.
7. **Use `wasm-bindgen` with hand-written exported types for the browser
   SDK.** Do not add `tsify`. The SDK exports few types, and the ADR-0016
   interface is small.
8. **Rune is pre-release and has no tagged version.** Pin one `dev` commit.
   Its `task::serve`, `Latest`, and headless test APIs exist at that commit.
9. **Keep the hand-rolled MSIX release.** `cargo-dist` builds no MSIX and
   no service registration. Add `cargo-auditable` and `cargo-cyclonedx` to
   the existing pipeline.
10. **The MSIX manifest and ADR-0044 disagreed.** The manifest starts the
    Agent as LocalService. ADR-0044 now pins the pipe owner to the
    `InariAgent` service SID, and stage 1 must prove that the packaged
    service receives it (§7.1).

## Inspected revisions

| Project | Commit | Date |
| --- | --- | --- |
| n0-computer/iroh (1.6.0) | `a1947ee205ef9ba41233a14b01896a5a220a2cb3` | 2026-12-04 |
| n0-computer/irpc (1.0.0) | `f62bc7b7d6a7dfad3703c2b346fff55658532768` | 2026-11-20 |
| n0-computer/iroh-blobs | `b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b` | 2026-11-19 |
| n0-computer/iroh-docs | `8cfeacb087b4b195b1930683aa4448e990da0659` | 2026-08-19 |
| n0-computer/iroh-gossip | `201a12521dbb93760e576d00c7387c0c334daf7f` | 2026-11-18 |
| n0-computer/iroh-examples | `6a8cfcdccc6a633c5608cb25e776cb52fd509dd3` | 2026-06-15 |
| n0-computer/noq | `e0086580dd979fc6344e808778cf367db4c71ab4` | 2026-12-04 |
| jamesmunns/postcard | `433518d70b8fef6f150522336c5ce04537fc99d1` | 2026-11-30 |
| algesten/str0m | `1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7` | 2026-12-05 |
| rustls/rustls (tag `v/0.23.48`) | `caa8b108a545eebbb9e7425a501660f464389a82` | 2026-12-03 |
| RustCrypto/rustls-rustcrypto | `69e771683955d7b32c96b11908e9a9b00f0d51fe` | 2026-11-09 |
| programatik29/tokio-rusqlite | `d336a0b27d24b5c125d7a402002cd015bbde1838` | 2026-11-20 |
| open-source-cooperative/keyring-rs | `6725f252d30289290d62f0db2f12b19d9dbfa2a2` | HEAD on 2026-12-07 |
| n0-computer/n0-future | `2078f4bb74a1df8ee8a913d7cc3de98bff107177` | HEAD on 2026-12-07 |
| rust-lang/cargo | `28e754670fb2e4a5f51d77c262e480e9e2b6303e` | HEAD on 2026-12-07 |
| astral-sh/uv | `03d0f8f8fec327067e9295136b3308018d76faee` | 2026-12-04 |
| mullvad/mullvadvpn-app | `7290ea8735ae30ee0320255d147d9856037b4720` | 2026-12-04 |
| firezone/firezone | `485517acc7c26714f3ec9a5acd2137b85e6426d7` | 2026-12-07 |
| rusqlite/rusqlite | `3a9b2d4e06385e439a06ec0f69206bbed459f27d` | 2026-12-03 |
| cljoly/rusqlite_migration | `5064861787f6f0d8123561eb8af94a03edbaf6d8` | 2026-11-23 |
| atuinsh/atuin | `5772c29393b574199c5e7d8dd0f37c743eaf38a9` | 2026-12-07 |
| openai/codex | `aea60fb80a6236f7c214239622ab127bf1089018` | 2026-12-07 |
| kotauskas/interprocess | `a2302b4798cbf239dd94b039b0f79865e87cd4be` | 2026-11-30 |
| mullvad/windows-service-rs | `82fe85adb2f50c9c0ee6761f148769f223a987ac` | 2026-07-15 |
| anomalyco/rune | `c94b13cf170f528b3b860abef1263103f76748cd` | 2026-12-07 |
| axodotdev/cargo-dist | `96b686daf95ec7cefa58e1a4a83d3772ccbe4f91` | 2026-12-06 |

The Rune commit is newer than the `a047e57` commit in
[rust-architecture-analogs-research.md](rust-architecture-analogs-research.md).

## Crate freshness

The repository's Dependabot configuration sets `cooldown.default-days: 7`
because "A release younger than a week has not had time to be yanked or
flagged" (`.github/dependabot.yml`). The registry data below comes from the
crates.io API on 2026-12-07.

| Crate | Latest stable | Published | Age on 2026-12-07 | Signal |
| --- | --- | --- | --- | --- |
| `iroh`, `iroh-relay`, `iroh-base`, `noq`, `noq-proto` | 1.6.0 | 2026-12-02 | **5 days** | n0, monthly releases |
| `irpc`, `irpc-derive` | 1.0.0 | 2026-11-09 | 28 days | n0, first 1.0 |
| `iroh-blobs` | 0.105.0 | 2026-11-13 | 24 days | pre-1.0 |
| `iroh-gossip` | 0.103.0 | 2026-11-16 | 21 days | pre-1.0 |
| `iroh-docs` | 0.101.0 | 2026-06-15 | 175 days | pre-1.0, still on irpc 0.17 |
| `postcard` | 1.2.0 | 2026-11-21 | 16 days | 2.0.0-rc.2 also exists |
| `serde` | 1.0.229 | 2026-07-18 | 142 days | stable |
| `rustls` | 0.23.48 | 2026-12-03 | **4 days** | frequent patch releases |
| `aws-lc-rs` | 1.19.0 | 2026-10-28 | 40 days | AWS |
| `rusqlite`, `libsqlite3-sys` | 0.43.0, 0.40.0 | 2026-11-15, 2026-11-11 | 22, 26 days | pre-1.0, active |
| `rusqlite_migration` | 2.9.0 | 2026-11-23 | 14 days | one maintainer |
| `tokio` | 1.54.1 | 2026-10-21 | 47 days | stable |
| `str0m` | 0.26.0 | 2026-11-22 | 15 days | pre-1.0 |
| `interprocess` | 2.4.11 | 2026-11-30 | 7 days | one maintainer |
| `windows-service` | 0.8.1 | 2026-05-08 | 213 days | Mullvad |
| `sd-notify` | 0.5.0 | 2026-03-09 | 273 days | small, stable API |
| `landlock` | 0.4.8 | 2026-11-20 | 17 days | Landlock maintainers |
| `seccompiler` | 0.5.0 | 2025-03-07 | 640 days | rust-vmm, Firecracker |
| `windows`, `windows-sys` | 0.101.0 | 2026-11-30 | 7 days | Microsoft |
| `keyring` | 4.2.0 | 2026-08-29 | 100 days | split into `keyring-core` and store crates |
| `wasm-bindgen`, `web-sys` | 0.2.130, 0.3.107 | 2026-10-30 | 38 days | wasm-bindgen org |
| `tsify` | 0.5.8 | 2026-08-23 | 106 days | one maintainer |
| `cargo-dist` | 0.34.0 | 2026-11-02 | 35 days | pre-1.0, axo |
| `cargo-auditable` | 0.7.8 | 2026-11-25 | 12 days | rust-secure-code |
| `cargo-cyclonedx` | 0.5.10 | 2026-11-06 | 31 days | CycloneDX |
| `insta` | 1.49.0 | 2026-10-03 | 65 days | stable |
| `proptest` | 1.12.0 | 2026-10-10 | 58 days | stable |

Source: `https://crates.io/api/v1/crates/<name>`, fields `max_stable_version`
and `created_at` of that version.

---

## 1. `contract`: wire types, irpc, serialization

### 1.1 Service definition

All three n0 protocol crates define one request enum with `#[rpc_requests]`
and declare the reply channel on each variant. Unary replies use
`oneshot::Sender<Result<T, E>>`. Streams use `mpsc::Sender<Result<T, E>>`.
[iroh-docs protocol.rs](https://github.com/n0-computer/iroh-docs/blob/8cfeacb087b4b195b1930683aa4448e990da0659/src/api/protocol.rs#L307-L330),
[iroh-blobs api/proto.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/api/proto.rs#L112-L155).

iroh-docs passes `rpc_feature = "rpc"` to the macro. The in-process actor
then compiles without `noq`, and only the `rpc` feature adds the remote
transport.
[irpc-derive lib.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/irpc-derive/src/lib.rs#L446-L475).
Inari does not need this split. The contract crate is always remote. Keep one
feature set.

**Pick.** One `#[rpc_requests(message = …)]` enum per ALPN. Each variant
holds one named request struct. Each reply is `Result<T, contract::Error>`
in the channel, so a refusal is a value, as in the irpc example
"A refusal is a value, not a closed connection".
[authorized-request.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L10-L18).

### 1.2 Per-request authorization

irpc's `IrohProtocol::accept` calls `Handler::handle_connection` and has no
admission hook.
[iroh_impl.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc/iroh_impl.rs#L170-L183).
The example `authorized-request.rs` implements `ProtocolHandler::accept`
itself, reads `conn.remote_id()` once, and loops on `read_request`.
[accept](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L443-L454).
`Authorized<T: RequiresCap>` is the only way to reach `T`:
`authorize(self, caps) -> Result<T, InvocationError>`.
[Authorized](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L270-L301).

iroh 1.6 adds a second, earlier gate. `EndpointHooks::after_handshake` runs
after TLS, knows the remote `EndpointId` and ALPN, and returns
`AfterHandshakeOutcome::Reject { error_code, reason }`. Hooks run in install
order. A rejected connection never reaches the `Router`.
[hooks.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint/hooks.rs#L68-L110),
[`Builder::hooks`](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L805-L815).
The hook must not keep a strong `Connection`. It can keep a
`WeakConnectionHandle`, which revocation can use to close the connection.

iroh-blobs uses a third style: an event sender with `ConnectMode` and
`RequestMode`, which can abort a request with `AbortReason::Permission`.
[events.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/provider/events.rs#L23-L101).
That design suits a library with optional policy. Inari's policy is not
optional.

**Pick.** Two gates, one Authority.

1. An `after_handshake` hook asks the Authority whether the `EndpointId` has
   an active Client Pairing, Client Grant, or Key Registration for this ALPN.
   Two cases admit an unknown key: the pairing ALPN, and the POS ALPN on the
   browser endpoint, because the browser iroh key lasts one page session
   (ADR-0047). On that endpoint the handler accepts only `Bind` until a
   `Bind` succeeds. Every other ALPN rejects unknown keys.
2. The contract wraps every non-pairing request in `Authorized<T>`, with a
   `RequiresGrant` trait in place of `RequiresCap`. The handler receives only
   the unwrapped `T` after the Authority checks the principal of the
   connection. For a native Client, the principal comes from `remote_id()`.
   For a browser, it is the Client Pairing that `Bind` proved on this
   connection. No `CapId` travels on the wire.

Keep the trait in `contract` and the Authority in the Agent. The
contract crate then states what each request needs, and only the Agent
decides.

### 1.3 Streaming and back-pressure

An irpc `mpsc` channel crosses a QUIC stream. Each frame carries a marker
that says whether to deliver the message, so a cancelled send does not reset
the stream.
[rpc.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L76-L90).
The client sets the local buffer, for example `server_streaming(req, 16)`.
[authorized-request.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L489-L496).
On a streaming request, the example sends a refusal as the first stream
item. [authorized-request.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L370-L375).

The example `accept` loop awaits each request before it reads the next one.
A long subscription then blocks the connection. Inari's handler must spawn
each streaming request on a `JoinSet` that the connection owns, and abort the
set when the connection closes.

### 1.4 Limits

`pub const MAX_MESSAGE_SIZE: u64 = 1024 * 1024 * 16;` is a constant. No
`Handler` or `Client` option changes it.
[rpc.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L146-L154).
The reader does not allocate the full size at once. "A full buffer doubles
in size, from `INLINE_FRAME_SIZE` up".
[rpc.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L1115-L1125).
So a peer must send the bytes to cost the memory.

postcard decodes "with one stack frame per level of nesting". irpc says a
recursive type lets a peer overflow the stack and abort the process.
[rpc.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L15-L18).

The QUIC layer bounds open streams. `max_concurrent_bidi_streams`,
`stream_receive_window`, and `receive_window` are on noq's
`TransportConfig`, which `Builder::transport_config` sets.
[transport.rs](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/config/transport.rs#L87-L155),
[endpoint.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L700-L711).

**Pick.** Bound memory in four places.

| Bound | Where | Effect |
| --- | --- | --- |
| Admission | `after_handshake` hook | An unknown peer opens no request stream outside the pairing ALPN |
| Stream count | `max_concurrent_bidi_streams` per endpoint | Worst case per connection is `count × 16 MiB` |
| Collection length | Bounded newtypes in `contract` | Decode fails past the limit, before a handler runs |
| Nesting | No recursive wire types | Fixed decode depth |

Document `limits.rs` in `contract` with each constant. Open an irpc
issue for a configurable maximum. Until it ships, do not claim a message
limit below 16 MiB in the README; claim the four bounds above.

### 1.5 Versioning in the ALPN

Every n0 protocol puts its major version as the last ALPN segment:
`/iroh-bytes/4`, `/iroh-sync/1`, `/iroh-gossip/1`.
[iroh-blobs protocol.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/protocol.rs#L406),
[iroh-docs net.rs](https://github.com/n0-computer/iroh-docs/blob/8cfeacb087b4b195b1930683aa4448e990da0659/src/net.rs#L18),
[iroh-gossip net.rs](https://github.com/n0-computer/iroh-gossip/blob/201a12521dbb93760e576d00c7387c0c334daf7f/src/net.rs#L36).
irpc lists "Any kind of versioning" as a non-goal.
[lib.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/lib.rs#L1-L60).

`Handler::skip_bad_requests(true)` fails one bad request and keeps the
connection, "so an old server rejects the new requests and keeps serving the
old ones".
[rpc.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L20-L33),
[`skip_bad_requests`](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L1640-L1651).
The client then gets `ErrorCode::RequestDecodeFailed` (code 4) through
`remote_code`.
[ErrorCode](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L190-L270).
A custom `accept` loop that uses `read_request` gets the same choice, because
`read_request` returns a bad request as an error and leaves the connection
open.
[read_request](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L1775-L1795).

The client side has a matching tool. `ConnectOptions::with_additional_alpns`
offers older ALPNs "*in addition* to the main ALPN", which "allows connecting
to servers that may only support older versions of your protocol".
[endpoint.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L1845-L1880).
The connection then reports the ALPN that the server chose.

**Pick.** ALPN `inari/<plane>/<Contract Major>`, for example
`inari/pos/1`, `inari/admin/1`, `inari/managed/1`, `inari/pair/1`. One
`pub const` per ALPN in `contract`. The Agent's `Router` registers the
current and previous major as two `accept` calls. The SDK connects with the
current major and offers the previous one as an additional ALPN. In the custom accept loop,
treat a decode failure as "skip and continue" only after the request
variants of the current major are complete. Never reorder or remove a
variant inside one major.

Reserve application close codes above irpc's range. irpc uses 1 to 8 and
treats any other non-zero code as `Other`.
[ErrorCode::KNOWN](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L246-L258).
Start Inari codes at `0x1000` so they never collide with a future irpc code.

### 1.6 postcard and schema evolution

irpc and iroh-base use `postcard` 1.x.
[irpc Cargo.toml](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/Cargo.toml#L28-L29).
postcard's wire format is "documented and stable" since 1.0. postcard 2.0
(now `2.0.0-rc.2`) implements wire specification 1.1.
[postcard README](https://github.com/jamesmunns/postcard/blob/433518d70b8fef6f150522336c5ce04537fc99d1/README.md#L27-L36).
Inari takes postcard through irpc. Do not add a direct postcard 2 dependency
until irpc moves.

The wire facts that decide evolution:

- An enum is a `varint(u32)` discriminant plus the variant body. The
  discriminant is the declaration index.
  [wire-format.md](https://github.com/jamesmunns/postcard/blob/433518d70b8fef6f150522336c5ce04537fc99d1/spec/mdbook/src/wire-format.md#L180-L186)
- A struct writes no length and no field names.
  [wire-format.md](https://github.com/jamesmunns/postcard/blob/433518d70b8fef6f150522336c5ce04537fc99d1/spec/mdbook/src/wire-format.md#L326)

Rules for `contract` inside one Contract Major:

| Change | Allowed | Reason |
| --- | --- | --- |
| Append a request variant | Yes | Old Agent skips it with `RequestDecodeFailed` |
| Append a variant to a reply or error enum | No | Old SDK fails to decode the whole reply |
| Add, remove, or reorder a struct field | No | Positions shift |
| Change an integer width | No | Varint ranges differ |
| Use `#[serde(flatten)]`, `untagged`, `skip_serializing_if` | No | postcard is not self-describing |
| Add a `#[non_exhaustive]` error with an `Unknown` catch-all | Only at the major bump | Design the catch-all into major 1 |

Reply and error enums need room for growth inside a major. Give each error
enum a last variant `Other { code: u32 }` from the start. New error kinds in
a later minor then travel as `Other` with a new code, and the SDK maps the
codes it knows.

### 1.7 Committed wire fixtures

iroh-blobs commits annotated hex dumps of encoded requests and compares them
with `assert_eq_hex!` from `iroh-test`.
[protocol.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/protocol.rs#L1034-L1071).
It also asserts `RequestType::POSTCARD_MAX_SIZE` with postcard's
`experimental-derive` `MaxSize`.
[protocol.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/protocol.rs#L434),
[Cargo.toml](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/Cargo.toml#L32).

**Pick.** One fixture file per request and reply type, under
`contract/tests/wire/<major>/`. Generate with `insta` binary snapshots
or a hex dump with comments. A failing fixture means a wire change. CI fails
when a fixture under a released major changes. Add fixtures for the previous
major and decode them in the current SDK and Agent, so a test proves the
"current and previous ALPN" promise.

### 1.8 Validated newtypes behind the wire

rust-analyzer keeps domain types unserializable, because "If a type is
serializable, then it is a part of some IPC boundary".
[architecture.md](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/docs/book/src/contributing/architecture.md#L505-L520).
serde's container attribute `#[serde(try_from = "Raw")]` runs a `TryFrom`
during decode, so a value that fails validation never exists.
[serde container attributes](https://serde.rs/container-attrs.html#try_from).
`nutype` 0.8.0 generates the same with sanitizers and validators, but it is
pre-1.0 and adds a proc macro per type.

**Pick.** Hand-written newtypes with private fields and `serde(try_from)`.
For collections, one generic `Bounded<T, const N: usize>` wrapper. Domain
types in `engine` stay unserializable. The Agent converts at the
handler edge.

## 2. `engine`: sans-IO cores

[rust-architecture-analogs-research.md §4](rust-architecture-analogs-research.md#4-sans-io-protocol-cores)
already selects sans-IO for pairing, the Session, and the Device Work engine.
This section fixes the API shape, the time type, and the test harness.

### 2.1 The API shape in four projects

| Project | Inputs | Outputs | Next deadline |
| --- | --- | --- | --- |
| noq-proto `Connection` | `handle_event(ConnectionEvent)`, `handle_timeout(now)`, `handle_network_change(hint, now)` | `poll_transmit(now, …)`, `poll() -> Option<Event>`, `poll_endpoint_events()` | `poll_timeout() -> Option<Instant>` |
| Firezone `ClientState` | `handle_tun_input`, `handle_network_input`, `handle_dns_response(…, now)`, `handle_timeout(now)` | `poll_packets`, `poll_transmit`, `poll_event`, `poll_dns_queries` | `poll_timeout() -> Option<Timestamp>` |
| str0m `Rtc` | `handle_input(Input)`, where `Input::Timeout(now)` is one variant | `poll_output() -> Output`, where `Output::Timeout(t)` ends the drain | inside `poll_output` |
| rustls 0.23 unbuffered | `process_tls_records(&mut [u8])` | `ConnectionState::{EncodeTlsData, TransmitTlsData, ReadTraffic, WriteTraffic, …}` | none (no timers) |

Sources:
[noq-proto connection/mod.rs](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/connection/mod.rs#L467-L515),
[`handle_event`](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/connection/mod.rs#L2258),
[`handle_timeout`](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/connection/mod.rs#L2474);
[Firezone client.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/libs/connlib/tunnel-proto/src/client.rs#L1731-L1770),
[`poll_event`](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/libs/connlib/tunnel-proto/src/client.rs#L2393-L2490);
[str0m lib.rs](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/src/lib.rs#L120-L190),
[`poll_output`](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/src/lib.rs#L1639),
[`handle_input`](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/src/lib.rs#L2083);
[rustls unbuffered.rs](https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/conn/unbuffered.rs#L182-L280).

The common rules:

1. Every input that depends on time takes `now`. The core never reads a clock.
2. Outputs are queues. The shell drains each `poll_*` until `None`.
3. One `poll_timeout` returns the earliest deadline. The shell sleeps until
   it or until the next input, then calls `handle_timeout(now)`.
4. Typed `handle_*` methods per input source (noq, Firezone) are easier to
   read than one `Input` enum (str0m). Firezone has 15 or more
   `handle_*` methods on one type and stays readable.

Firezone's core also takes randomness as input: `Node::new(seed: [u8; 32],
now, anchor)`.
[snownet node.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/libs/connlib/snownet/src/node.rs#L187).

### 2.2 Time type

noq-proto and str0m take `std::time::Instant`. Firezone takes
`jiff::Timestamp` and converts at the shell with a `clock::Anchor` that
holds "A `Timestamp` and an `Instant` captured at the same moment".
[clock lib.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/libs/clock/src/lib.rs#L10-L42).
A seeded simulation fixes both the RNG seeds and "clock anchor", so "the
same input always produces the same run".
[simulation README](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/tests/simulation/README.md#L1-L8).

Inari stores lease expiry, Client Grant expiry, and pairing expiry in SQLite.
An `Instant` does not survive a restart, and its epoch is opaque. A wall-clock
`Timestamp` survives and serializes.

**Pick.** `jiff::Timestamp` as the engine's `now`, with the Firezone anchor
in the shell to arm tokio timers. Persist timestamps as integer
milliseconds. `jiff` 1.0.3 (2026-11-24) passes the cooldown. 1.1.0 was
published on 2026-12-02 and passes on 2026-12-09. The Agent shell must also
detect a wall-clock jump against the monotonic clock and feed it to the
engine as an input, because a lease expiry must not fire early when an
operator corrects the clock. This is my inference; no inspected project
handles it.

### 2.3 Inari engine shape

Device Work has one rule that a network protocol does not: an acceptance is
not a reply until it is durable (ADR-0005, ADR-0013). So the engine emits a
`Persist` effect, and the shell reports the commit back as an input.

```rust
impl DeviceWork {
    pub fn handle_submit(&mut self, req: Submit, now: Timestamp);
    pub fn handle_committed(&mut self, batch: BatchId, now: Timestamp);
    pub fn handle_driver_event(&mut self, ev: DriverEvent, now: Timestamp);
    pub fn handle_timeout(&mut self, now: Timestamp);

    pub fn poll_timeout(&self) -> Option<Timestamp>;
    /// Persist, StartDriver, CancelDriver, Reply. Reply never precedes the
    /// Persist that it depends on.
    pub fn poll_effect(&mut self) -> Option<Effect>;
}
```

The pairing core has the same shape with `handle_assertion`,
`handle_approval`, and `handle_timeout`. Put randomness in as an input: the
shell passes a seed at construction, as Firezone does.

Enforce purity with the dependency graph and one lint. `engine` has no
`tokio`, `iroh`, or `rusqlite` dependency. A `clippy.toml` in the crate
directory adds `disallowed-methods` for `std::time::Instant::now`,
`std::time::SystemTime::now`, and `jiff::Timestamp::now`. Firezone uses the
same clippy mechanism for other rules.
[clippy.toml](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/clippy.toml).

### 2.4 How they test it

| Project | Harness | Generator |
| --- | --- | --- |
| noq-proto | `Pair` holds client, server, `epoch`, and `time`. `step` drives both sides. `advance_time` jumps to the earliest `next_wakeup`. | `TestOp` enum with `#[derive(Arbitrary)]` from `test-strategy`, run by `proptest` |
| Firezone | `tests/simulation`: real state machines against simulated peers, checked against a model after every transition | AFL++ fuzzer bytes. The corpus is the regression suite. |
| str0m | `TestRtc` pairs two `Rtc` instances, each with its own `last: Instant`. `progress(l, r)` moves output from one side to the other. | Integration tests per feature |

Sources:
[noq util.rs `Pair`](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/tests/util.rs#L48-L60),
[`step`, `drive`, `advance_time`](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/tests/util.rs#L163-L300),
[random_interaction.rs](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/tests/random_interaction.rs#L1-L30),
[proptests.rs](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/tests/proptests.rs#L1-L22);
[str0m tests/common.rs](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/tests/common.rs#L73-L80),
[`progress`](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/tests/common.rs#L214);
[Firezone simulation README](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/tests/simulation/README.md),
[tunnel-proto Cargo.toml](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/libs/connlib/tunnel-proto/Cargo.toml#L59-L63).

**Pick.** Copy the noq-proto pattern first, because it needs no fuzzer
infrastructure. A `Harness` in `engine/src/tests/` holds the engine, a
fake store that commits or crashes on command, a fake Driver, and a
`Timestamp`. A `TestOp` enum (`Submit`, `Commit`, `CrashBeforeCommit`,
`DriverOk`, `DriverError`, `DriverSilent`, `AdvanceTime`, `Restart`) derives
`Arbitrary` with `test-strategy` 0.4.5. After every op, check the invariants:
no Reply before its Persist, no Device Work leaves Outcome Unknown without
Job Reconciliation, and no lease outlives its expiry. Add the Firezone AFL++
route only when proptest stops finding bugs.

## 3. Agent store: rusqlite actor

### 3.1 rusqlite and bundled SQLite

`rusqlite` 0.43.0 (2026-11-15) fixes three use-after-free bugs in
`ChangesetIter`, `column_metadata`, and `Filter::in_values`.
[v0.43.0 release](https://github.com/rusqlite/rusqlite/releases/tag/v0.43.0).
Do not use an older version.

At the inspected commit, `libsqlite3-sys` 0.40 bundles SQLite 3.54.1.
[sqlite3.h](https://github.com/rusqlite/rusqlite/blob/3a9b2d4e06385e439a06ec0f69206bbed459f27d/libsqlite3-sys/sqlite3/sqlite3.h#L149).
The `bundled` feature compiles SQLite with `SQLITE_DEFAULT_FOREIGN_KEYS=1`,
`SQLITE_ENABLE_API_ARMOR`, `SQLITE_THREADSAFE=1`, and
`SQLITE_ENABLE_LOAD_EXTENSION=1`.
[build.rs](https://github.com/rusqlite/rusqlite/blob/3a9b2d4e06385e439a06ec0f69206bbed459f27d/libsqlite3-sys/build.rs#L200-L214).
The Rust `load_extension` API stays off unless its feature is on.
[Cargo.toml features](https://github.com/rusqlite/rusqlite/blob/3a9b2d4e06385e439a06ec0f69206bbed459f27d/Cargo.toml#L148-L215).
The default features are `cache` and `ffi-sqlite-wasm-rs`. The second one
only applies to WebAssembly targets.

**Pick.** `rusqlite = { version = "0.43", default-features = false,
features = ["bundled", "backup", "cache"] }`. `bundled` gives one SQLite
version on Windows, macOS, and Linux, so `STRICT` tables and every pragma
below exist on every host. Do not enable `load_extension`.

### 3.2 Durability mode

The SQLite documentation states: "FULL is atomic, consistent, isolated, and
durable (ACID) in WAL mode and is atomic, consistent, and isolated with a
rollback journal." With a rollback journal, durability across power loss
needs `EXTRA`.
[PRAGMA synchronous](https://www.sqlite.org/pragma.html#pragma_synchronous).
On macOS, plain `fsync` does not flush the drive cache. SQLite uses
`F_FULLFSYNC` only when `PRAGMA fullfsync` is on. Its default is off.
[PRAGMA fullfsync](https://www.sqlite.org/pragma.html#pragma_fullfsync).

Production evidence:

| Project | Library | Mode |
| --- | --- | --- |
| Zed | own `sqlez` on `libsqlite3-sys` | WAL, `synchronous=NORMAL`, one writer thread per file |
| atuin | sqlx pool for reads, rusqlite for the write path | `synchronous=NORMAL`, `busy_timeout` 5 s, one writer connection behind a mutex |
| iroh-blobs | redb | metadata actor owns the database, `Durability::Immediate` |
| Codex | `sqlx` 0.9.0 SQLite, patched from a git fork | not inspected |
| jj | no SQLite | own files and `gix` |

atuin moved its write path from sqlx to rusqlite and states why: "Through
sqlx each statement is a round trip to its connection's worker thread, which
cost more than the statements themselves".
[write.rs](https://github.com/atuinsh/atuin/blob/5772c29393b574199c5e7d8dd0f37c743eaf38a9/crates/atuin-client/src/ai_session/database/write.rs#L1-L6),
[pragmas](https://github.com/atuinsh/atuin/blob/5772c29393b574199c5e7d8dd0f37c743eaf38a9/crates/atuin-client/src/ai_session/database/write.rs#L84-L95).
jj: [Cargo.toml](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/Cargo.toml#L66).
Codex: [Cargo.toml](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/Cargo.toml#L529-L542).
Zed and iroh-blobs: see
[rust-architecture-analogs-research.md §7](rust-architecture-analogs-research.md#7-durable-local-state).

No inspected project uses `synchronous=FULL`. Each accepts the loss of the
last commit. Inari cannot accept it, so Inari is on its own here, and the
crash tests in §3.6 must prove the setting.

**Pick.** Set these on open, in this order, and read each one back:

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = FULL;
PRAGMA fullfsync = ON;           -- macOS only; no effect elsewhere
PRAGMA foreign_keys = ON;
PRAGMA trusted_schema = OFF;
PRAGMA busy_timeout = 0;         -- one connection; contention is a bug
```

### 3.3 Schema rules

`STRICT` tables reject a value that does not match the column type. SQLite
added them in 3.37.0.
[STRICT tables](https://www.sqlite.org/stricttables.html).
The bundled 3.54.1 has them.

**Pick.** Every table is `STRICT`. Store timestamps as `INTEGER` milliseconds
(§2.2). Store identifiers as `BLOB` of fixed length, with a `CHECK
(length(x) = 32)` for an `EndpointId`.

### 3.4 Migrations

| Option | Version | Mechanism | Fit |
| --- | --- | --- | --- |
| `rusqlite_migration` | 2.9.0 (2026-11-23) | Ordered `M::up` list, one transaction per migration, `PRAGMA user_version`, `validate()` on an in-memory database | Good. One maintainer. |
| `refinery` | 0.10.0 (2026-10-02) | Migration history table, many database drivers, files or embedded | Too general. A second history beside `user_version`. |
| Hand-made with `user_version` | none | Zed's `sqlez` does this with a `Domain` and a `MIGRATIONS` array | About 40 lines. Full control. |

Sources:
[rusqlite_migration lib.rs](https://github.com/cljoly/rusqlite_migration/blob/5064861787f6f0d8123561eb8af94a03edbaf6d8/rusqlite_migration/src/lib.rs#L529-L930),
[one transaction per migration](https://github.com/cljoly/rusqlite_migration/blob/5064861787f6f0d8123561eb8af94a03edbaf6d8/rusqlite_migration/src/lib.rs#L625-L630),
[refinery README](https://github.com/rust-db/refinery),
[sqlez domain.rs](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/crates/sqlez/src/domain.rs).

ADR-0045 gives the Rust Agent a fresh store. The schema starts at version 1
with no history to carry.

**Pick.** `rusqlite_migration` 2.9.0 with `M::up(...).foreign_key_check()`
and a unit test that calls `MIGRATIONS.validate()`. Treat each `M::up` as
immutable once released, and add a test that hashes the SQL text of every
released migration, as Zed's `sqlez` refuses a changed past migration. A
store whose `user_version` is greater than the Agent knows refuses to open.
That case means a downgrade, and the Agent must not write a newer schema.
If the crate stops getting releases, the hand-made form replaces it in one
file.

### 3.5 The single-writer actor

Copy the iroh-blobs metadata actor: one thread owns the `Connection`, takes
commands from one bounded channel, and groups queued commands into one write
transaction.
[store/fs.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/store/fs.rs#L1-L53).
Use a `std::thread`, not `spawn_blocking`, because the actor lives as long as
the Agent. Use `tokio::sync::mpsc::channel(n)` with `blocking_recv` in the
actor, and `oneshot` replies.

`tokio-rusqlite` 0.10.0 offers `Connection::call(closure)` on one thread.
It uses `crossbeam_channel::unbounded`.
[lib.rs](https://github.com/programatik29/tokio-rusqlite/blob/d336a0b27d24b5c125d7a402002cd015bbde1838/src/lib.rs#L376-L390).
That breaks the bounded-channel rule, and a closure per call cannot group
several commands into one transaction. Reject it.

Open the transaction with `TransactionBehavior::Immediate`, as atuin does,
so a write never upgrades from a read lock.
[write.rs](https://github.com/atuinsh/atuin/blob/5772c29393b574199c5e7d8dd0f37c743eaf38a9/crates/atuin-client/src/ai_session/database/write.rs#L14).
The actor reports `handle_committed(batch)` to the engine only after
`commit()` returns (§2.3).

### 3.6 Backup, restore, and crash tests

rusqlite's `backup` feature exposes `Connection::backup`, `restore`, and a
`Backup` with `step(num_pages)` and `run_to_completion`.
[backup.rs](https://github.com/rusqlite/rusqlite/blob/3a9b2d4e06385e439a06ec0f69206bbed459f27d/src/backup.rs#L64-L110),
[`step`](https://github.com/rusqlite/rusqlite/blob/3a9b2d4e06385e439a06ec0f69206bbed459f27d/src/backup.rs#L265-L300).
The online backup copies a consistent snapshot while the source stays open.
[SQLite backup API](https://www.sqlite.org/backup.html).

**Pick.** Backup runs inside the actor with `step(256)` between command
batches, so writes continue. The backup target is a temporary file that the
Agent fsyncs and renames. Restore stops the actor, verifies `PRAGMA
integrity_check` and `user_version` on the candidate, then swaps files. Never
copy the database file with a file copy while the WAL is live.

iroh-blobs mounts the store through LazyFS, which "holds every write in its
cache until it is synced, and drops the cache on command, as a power cut
would". A child process (the test binary again) writes and exits. The parent
drops the cache and reopens. A canary file proves that the drop happened.
CI pins LazyFS 0.2.0, "The LazyFS release etcd's robustness suite runs on".
[lazyfs_tests.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/store/fs/lazyfs_tests.rs#L1-L40),
[ci.yaml](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/.github/workflows/ci.yaml#L170-L200).

**Pick.** Copy that harness for the store. The child accepts Device Work and
prints each acknowledged ID to stdout after `handle_committed`. The parent
drops the LazyFS cache, reopens, and asserts that every printed ID exists.
Run it in a Linux CI job only, as iroh-blobs does. As a negative control, run it once
with `synchronous=NORMAL` and expect a failure, so the test proves it can
detect the loss.

## 4. Agent shell: the `inari` binary

### 4.1 Three iroh endpoints

Builder facts at iroh 1.6.0:

- `presets::Empty` applies nothing. `crypto_provider` is then mandatory and
  covers "TLS for encryption and authentication of iroh connections
  themselves", relay HTTPS, and pkarr publishing.
  [presets.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint/presets.rs#L30-L45),
  [`crypto_provider`](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L786-L803).
- rustls 0.23.48 exports `aws_lc_rs::kx_group::X25519MLKEM768`.
  [aws_lc_rs/mod.rs](https://github.com/rustls/rustls/blob/caa8b108a545eebbb9e7425a501660f464389a82/rustls/src/crypto/aws_lc_rs/mod.rs#L247-L265).
  Build the provider from `aws_lc_rs::default_provider()` with
  `kx_groups: vec![X25519MLKEM768]` (ADR-0048).
- `clear_ip_transports`, `clear_relay_transports`, `relay_mode(RelayMode::
  {Disabled, Default, Staging, Custom(RelayMap)})`, `clear_address_lookup`,
  `bind_addr`, `hooks`, and `transport_config` are on the builder.
  [endpoint.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L371-L852),
  [`RelayMode`](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L2051-L2063).
- Feature flags: `tls-ring` is in iroh's default set. `tls-aws-lc-rs` is
  separate, and "Use aws-lc-rs as the crypto backend, unless `ring` is also
  enabled".
  [iroh Cargo.toml](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/Cargo.toml#L149-L166).
  `iroh-relay`'s `server` feature enables `tls-ring`.
  [iroh-relay Cargo.toml](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh-relay/Cargo.toml#L130-L160).
  So `ring` links into the Agent through the embedded relay even with
  `default-features = false` on iroh. The explicit `crypto_provider` still
  decides the key exchange. A `cargo deny` ban on `ring` cannot hold; test
  the negotiated group instead.

**Pick.** One `fn endpoint_base(secret, alpns) -> Builder` that starts from
`presets::Empty`, sets the PQ-only provider, the `after_handshake` hook
(§1.2), and a `QuicTransportConfig` with a low `max_concurrent_bidi_streams`.
Each endpoint then adds only its own lines:

| Endpoint | Added lines |
| --- | --- |
| Main (native Clients, Controller) | `relay_mode(Custom(managed relays))`, address lookup on |
| Browser | `clear_ip_transports()`, `relay_mode(Custom(embedded relay URL))`, `clear_address_lookup()` |
| Loopback admin | `bind_addr(127.0.0.1:0)`, `relay_mode(Disabled)`, `clear_address_lookup()` |

Add an integration test per endpoint that connects and asserts the
negotiated group. iroh does not expose it on `Connection` today, so the test
uses a rustls `KeyLog` or a provider wrapper that counts calls. This is my
inference; no inspected project tests it.

### 4.2 Embedded relay

The iroh-relay server facts are in
[browser-agent-transport-research.md](browser-agent-transport-research.md#embedded-relay).
Two more facts matter for the shell:

- `ServerConfig { relay, quic, metrics_addr }`. Set `quic: None`. The QUIC
  address-discovery server needs TLS and has no use on a relay that serves
  only `ws://`.
  [server.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh-relay/src/server.rs#L113-L121).
- `Limits::client_rx` sets a per-client byte rate. `accept_conn_limit` and
  `accept_conn_burst` are "Not currently implemented, setting this has no
  effect."
  [Limits](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh-relay/src/server.rs#L574-L598).
  The Agent must bound relay connections itself, in `AccessControl::on_connect`
  with a counter that the `on_disconnect` guard decrements.
  [Access guard](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh-relay/src/server.rs#L396-L415).

### 4.3 Service integration

| OS | Crate or tool | Version | Who uses it |
| --- | --- | --- | --- |
| Windows | `windows-service` | 0.8.1 | Mullvad (maintainer), Firezone (`windows-service = "0.8.1"`) |
| Linux | `sd-notify` | 0.5.0 | Firezone sends `NotifyState::Ready` |
| macOS | launchd plist, no crate | none | Firezone headless client |

Sources:
[Firezone Cargo.toml](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/Cargo.toml#L242-L318),
[Firezone linux.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/headless-client/src/linux.rs#L93).
Firezone's comment on `sd-notify`: "This is a pure Rust re-implementation, so
it isn't vulnerable to CVE-2024-3094".

`windows-service` 0.8.1 has `ServiceControl::Preshutdown`,
`Service::update_failure_actions`, and
`set_failure_actions_on_non_crash_failures`.
[service.rs](https://github.com/mullvad/windows-service-rs/blob/82fe85adb2f50c9c0ee6761f148769f223a987ac/src/service.rs#L1148-L1211),
[failure actions](https://github.com/mullvad/windows-service-rs/blob/82fe85adb2f50c9c0ee6761f148769f223a987ac/src/service.rs#L1691-L1830).

**Pick.** `windows-service` 0.8.1 with `Preshutdown`, so the Agent can drain
the store before Windows stops it, and failure actions that restart the
service. `sd-notify` 0.5.0 with `Type=notify` and `WatchdogSec`, sending
`Ready` only after the store opens and the endpoints bind. On macOS, a
LaunchDaemon plist with `KeepAlive`, installed by the package. No crate is
needed. `objc2-service-management` 0.3.2 binds `SMAppService` but only helps
an app bundle register its own daemon. Device Center does not own the Agent's
life cycle.

### 4.4 Key Registration channel

ADR-0044 fixes the OS checks. Firezone's code is the reference
implementation of both:

- **Linux.** `getsockopt(SO_PEERPIDFD)` gives "a pidfd pinned to the peer
  process". The PID comes from `/proc/self/fdinfo/<pidfd>`. Then
  `/proc/<pid>/exe` must not be `(deleted)` and must match an allowlist.
  On `ENOPROTOOPT` (kernel older than 6.5), Firezone accepts the peer
  without the binary check.
  [peer_check/linux.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/gui-client/ipc-protocol/src/unix/peer_check/linux.rs#L40-L95).
- **Windows.** The pipe owner is pinned to LocalSystem. ACEs grant full
  access to LocalSystem and read/write to "any process carrying the Firezone
  package's `WIN://SYSAPPID` identity attribute (a conditional ACE …)". No
  Administrators grant. Firezone uses `tokio::net::windows::named_pipe`,
  not `interprocess`.
  [windows.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/gui-client/ipc-protocol/src/windows.rs#L25-L62).

`interprocess` 2.4.11 has `peer_creds` on Unix (`ucred`, `xucred`,
`getpeereid`) and `client_process_id` on Windows, and sets
`PIPE_REJECT_REMOTE_CLIENTS` and `FILE_FLAG_FIRST_PIPE_INSTANCE`.
It has no `SO_PEERPIDFD` code.
[peer_creds](https://github.com/kotauskas/interprocess/tree/a2302b4798cbf239dd94b039b0f79865e87cd4be/src/os/unix/local_socket/peer_creds),
[create_instance.rs](https://github.com/kotauskas/interprocess/blob/a2302b4798cbf239dd94b039b0f79865e87cd4be/src/os/windows/named_pipe/listener/create_instance.rs#L80-L105).

**Pick.** Keep `interprocess` 2.4.11 as selected, for one portable listener
type. Add an Inari `peer_check` module per OS that takes the raw handle and
copies Firezone's logic. Two changes from Firezone:

1. On Linux, fail closed on `ENOPROTOOPT`. A Key Registration grants
   administrator rights, so "no better signal" is not acceptable. The Linux
   support floor becomes kernel 6.5.
2. Admit the CLI by a separate rule (ADR-0044 says the binary check cannot
   tell the CLI from the service). Firezone avoids the problem: its CLI talks
   to the GUI, never to the daemon.
   [peer_check/linux.rs](https://github.com/firezone/firezone/blob/485517acc7c26714f3ec9a5acd2137b85e6426d7/rust/gui-client/ipc-protocol/src/unix/peer_check/linux.rs#L14-L30).

### 4.5 Driver worker supervision

**Spawn.** Codex re-runs one binary under a different name: "the
`codex-exec` CLI can check if its arg0 is `codex-linux-sandbox` and, if so,
execute as if it were `codex-linux-sandbox`".
[linux-sandbox README](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/linux-sandbox/README.md).
Inari uses a hidden subcommand instead (`inari driver-worker`), because a
subcommand needs no second file name on Windows.

**Tie the child's life to the parent.**

| OS | Mechanism | Evidence |
| --- | --- | --- |
| Windows | Job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` | cargo `job.rs`; uv `uv-windows/src/job.rs` |
| Linux | `PR_SET_PDEATHSIG` with `SIGKILL`, plus a pidfd in the parent | Codex README, parent-death `SIGKILL` |
| All | Worker exits on EOF of its control pipe | my inference |

Sources:
[cargo job.rs](https://github.com/rust-lang/cargo/blob/28e754670fb2e4a5f51d77c262e480e9e2b6303e/src/util/job.rs#L1-L20),
[uv job.rs](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/crates/uv-windows/src/job.rs#L1-L80).

**Sandbox per OS.** Codex is the one production Rust project with a
maintained sandbox on all three systems at the inspected commit.

| OS | Codex | Crates |
| --- | --- | --- |
| Linux | `PR_SET_NO_NEW_PRIVS` and seccomp in process, bubblewrap for the file system. Landlock is "legacy" and rejected for file-system policies. | `seccompiler`, `landlock` (legacy), external `bwrap` |
| macOS | `/usr/bin/sandbox-exec` with a `(deny default)` SBPL policy "inspired by Chrome's sandbox policy". Only the `/usr/bin` path is trusted. | none |
| Windows | `CreateRestrictedToken` with `DISABLE_MAX_PRIVILEGE`, `LUA_TOKEN`, and `WRITE_RESTRICTED`, plus restricting SIDs | `windows-sys` |

Sources:
[linux-sandbox lib.rs](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/linux-sandbox/src/lib.rs#L1-L5),
[seccomp.rs](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/linux-sandbox/src/seccomp.rs#L1-L5),
[linux-sandbox Cargo.toml](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/linux-sandbox/Cargo.toml#L33-L37),
[seatbelt.rs](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/sandboxing/src/seatbelt.rs#L100-L105),
[seatbelt_base_policy.sbpl](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/sandboxing/src/seatbelt_base_policy.sbpl),
[token.rs](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/windows-sandbox-rs/src/token.rs#L499-L512).

Codex's threat model differs from Inari's. Codex runs arbitrary user
commands, so it needs file-system views (bubblewrap) and a seccomp
deny-list (`SeccompAction::Allow` as default).
[seccomp.rs](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/linux-sandbox/src/seccomp.rs#L355-L357).
An Inari Driver runs Inari code, and the Agent brokers every resource
(ADR-0024). The Driver needs no path and no new socket. It uses only
inherited handles. That is Chromium's broker and target model: "a restricted
token", a job object, an alternate desktop, and the "Untrusted integrity
level".
[Chromium sandbox design](https://chromium.googlesource.com/chromium/src/+/main/docs/design/sandbox.md).

**Pick.**

- **Linux.** `landlock` 0.4.8 with a ruleset that handles every file-system
  and TCP access right and allows none, then `seccompiler` 0.5.0 with a
  default-deny allowlist, after `PR_SET_NO_NEW_PRIVS`. No bubblewrap: an
  empty Landlock ruleset is enough when the Driver opens no path, and it
  avoids a runtime dependency on a distro binary. Landlock fails closed:
  refuse to start a Driver when the kernel does not enforce the ruleset.
- **macOS.** Copy Codex: exec through `/usr/bin/sandbox-exec -p <policy>`
  with `(deny default)` and only the operations that inherited file
  descriptors need. Apple deprecated `sandbox-exec` but Chromium and Codex
  still rely on the same mechanism.
- **Windows.** Restricted token with the Codex flags, Untrusted or Low
  integrity, and a job object with `KILL_ON_JOB_CLOSE` and an active-process
  limit of 1. The Agent duplicates device handles into the worker.
  AppContainer is stronger but adds capability SIDs and profile management;
  no inspected Rust project ships it for a broker model. Revisit it after the
  restricted token works.
- **Rejected.** `extrasafe` 0.5.1 and `birdcage` 0.8.1 have no release since
  April 2024. `hakoniwa` 1.8.1 builds namespaces and is Linux only, with low
  use (8,218 downloads in 90 days).

## 5. `sdk`: native and WebAssembly

### 5.1 Session as a sans-IO core

The Session has the same shape as the engine (§2.3): `handle_connected`,
`handle_bound`, `handle_closed`, `handle_agent_boot_id`, `handle_timeout`,
`poll_timeout`, and `poll_effect` (`Dial`, `SendBind`, `Resubscribe`,
`Notify(ConnectionState)`). Rune's step machines add the fencing rule: "the
state that started it keeps the attempt, and its answer carries it back", so
an answer to an earlier dial never matches a later state.
[machine.rs](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/crates/rune-core/src/machine.rs#L49-L62).
Put an `Attempt` counter in each `Dial` effect and drop any input whose
attempt is stale.

`std::time::Instant::now()` panics on `wasm32-unknown-unknown`, which is why
[`web-time`](https://docs.rs/web-time/1.1.0/web_time/) exists. A core that
takes `now: Timestamp` as input avoids the problem. Only the thin driver
reads a clock: `jiff` with its `js` feature in the browser.

The driver needs one async runtime story for both targets. iroh uses
`n0_future::time::{Instant, sleep_until}` and
`n0_future::task::{JoinSet, AbortOnDropHandle}` for this.
[iroh src](https://github.com/n0-computer/iroh/tree/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src).
n0-future states its purpose: "Make it easier to write async code that is
Wasm-compatible".
[n0-future README](https://github.com/n0-computer/n0-future/blob/2078f4bb74a1df8ee8a913d7cc3de98bff107177/README.md).

**Pick.** `n0-future` 0.3.2 in the SDK driver. It is already in the
dependency tree through iroh and irpc.

### 5.2 iroh in the browser at 1.6

- The build alias is `wasm_browser = all(target_family = "wasm",
  target_os = "unknown")`.
  [build.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/build.rs).
- In that build, `portmapper` and `noq`'s tokio runtime are absent. The
  browser build adds `wasm-bindgen-futures`, `time` with `wasm-bindgen`,
  and `getrandom` 0.4 with `wasm_js`.
  [iroh Cargo.toml](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/Cargo.toml#L75-L92).
- `clear_ip_transports` and `dns_resolver` are `#[cfg(not(wasm_browser))]`.
  [endpoint.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L509-L522).
- The rest is in
  [browser-agent-transport-research.md](browser-agent-transport-research.md#iroh-16-facts):
  relay only, plain `ws://` works, no npm package.

**Post-quantum gap.** n0's `browser-echo` uses `tls-ring`.
[browser-echo Cargo.toml](https://github.com/n0-computer/iroh-examples/blob/6a8cfcdccc6a633c5608cb25e776cb52fd509dd3/browser-echo/Cargo.toml).
ring has no ML-KEM (ADR-0048). On 2026-12-07, `rustls-rustcrypto` from the
RustCrypto organization is at `0.1.0-pre.0` and its manifest has no ML-KEM
dependency.
[rustls-rustcrypto Cargo.toml](https://github.com/RustCrypto/rustls-rustcrypto/blob/69e771683955d7b32c96b11908e9a9b00f0d51fe/Cargo.toml).
Several single-author crates claim a pure-Rust X25519MLKEM768 provider:
`rustls-pq-rustcrypto` 0.1.6, `rustls-provider-rustcrypto-pq` 0.1.1,
`rustls-provider-libcrux-pq` 0.1.1. None comes from the rustls, RustCrypto,
or Cryspen organizations, and none has an audit. The ADR-0048 blocker
stands. The prototype can test one of them, but the release cannot ship it.

### 5.3 Bindings

| Option | Version | Fit |
| --- | --- | --- |
| `wasm-bindgen` only | 0.2.130 | Exported structs, classes, and C-style enums get `.d.ts` output. No serde round trip. |
| `wasm-bindgen` + `tsify` | 0.5.8 | Generates TypeScript types from serde types and converts through `serde-wasm-bindgen` |
| `wasm-bindgen` + `serde-wasm-bindgen` | 0.6.5 (2024-02-27) | n0's `browser-echo` uses it for events |

`tsify` has one maintainer. The fork `tsify-next` 0.5.6 has had no release
since 2025-04-20.

The ADR-0016 surface is three calls (`preflight`, `submit`, `subscribe`).
The browser-agent research already keeps the WebCrypto `sign` callback in
JavaScript.
[browser-agent-transport-research.md](browser-agent-transport-research.md#browser-sdk-build-and-shipping).
A serde-derived JS type would also expose `contract` wire types to
JavaScript, which breaks the rule that only the contract crate is
serializable (§1.8).

**Pick.** `wasm-bindgen` 0.2.130 only, with a small `js` module of
`#[wasm_bindgen]` classes written for JavaScript callers. Pin it with `=`,
because the `wasm-bindgen-cli` version must match the library version.
`browser-echo` pins `wasm-bindgen = "=0.2.122"` for the same reason.
Take `sign` as a `js_sys::Function` that returns a Promise of 64 bytes, so
the non-extractable WebCrypto key never enters Rust. That removes the need
for `web-sys` `SubtleCrypto` features in the SDK.

### 5.4 Bundle size

`browser-echo` uses `opt-level = "z"`, `lto = true`, `codegen-units = 1`,
`panic = "abort"`, `strip = "symbols"`, and `wasm-opt -Os`. Its deployed
module is 1.1 MB with gzip
([browser-agent-transport-research.md](browser-agent-transport-research.md#irpc-and-size)).

**Pick.** Copy that profile as `[profile.wasm-release]` in the workspace,
so native builds keep `opt-level = 3`. Keep `tracing-subscriber` out of the
WebAssembly build. The `env-filter` feature pulls in a regex engine. Measure
each release with `twiggy top` and fail CI above a size budget that the
first prototype sets.

### 5.5 Native identity storage

The `keyring` README tells application developers to "take dependencies on
the keyring-core crate and the specific credential stores they want". The
`keyring` crate itself is now a compatibility wrapper and a CLI sample.
[keyring-rs README](https://github.com/open-source-cooperative/keyring-rs/blob/6725f252d30289290d62f0db2f12b19d9dbfa2a2/README.md).
Codex still uses `keyring` 3.6 with per-OS features.
[codex-keyring-store Cargo.toml](https://github.com/openai/codex/blob/aea60fb80a6236f7c214239622ab127bf1089018/codex-rs/keyring-store/Cargo.toml).

| Store crate | Version | Published |
| --- | --- | --- |
| `keyring-core` | 1.1.0 | 2026-11-20 |
| `apple-native-keyring-store` | 1.0.3 | 2026-11-22 |
| `windows-native-keyring-store` | 1.1.0 | 2026-05-24 |
| `dbus-secret-service-keyring-store` | 1.1.0 | 2026-12-01 (cooldown clears 2026-12-08) |
| `linux-keyutils-keyring-store` | 1.0.0 | 2026-04-21 |

**Pick.** Replace the workspace `keyring = "4"` with `keyring-core` plus one
store per OS for Device Center and CLI identities. On Linux, use Secret
Service for a desktop session and keyutils for a headless CLI. The Agent
service does not use a keyring: its key is a file in its state directory
with an owner-only ACL, because LocalSystem and system daemons have no user
keyring.

## 6. Device Center on Rune

### 6.1 Status

- Repository created 2026-10-22. Default branch `dev`. 9,744 stars on
  2026-12-07. Every crate is `0.0.1`, and no git tag exists.
- "Rune is pre-release. Pin a rev of `dev`; `dev` is never rewritten."
  Cargo does not inherit `[patch.crates-io]`, so the consumer's workspace
  root must patch `winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal`,
  `naga`, and four `accesskit_*` crates at the same rev.
  [README](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/README.md#L45-L75).
- `scripts/check_rune_pins.py` checks that every Rune line uses one URL and
  one rev. Development snapshots `0.0.0-dev.N` can appear on crates.io as
  `rune-ui`, but "Pinning a `dev` git revision above remains the supported
  way".
  [README](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/README.md#L75-L92).
- Production users: the repository ships an `opencode` theme. I found no
  released product that names Rune as its toolkit. Evidence is thin.

The patch block is workspace-wide. It also changes `winit` and `wgpu` for
any other crate in the Inari workspace that depends on them. Today that is
only Device Center, so the cost is acceptable. Run Rune's pin check in Inari
CI on every bump.

### 6.2 API at the pinned commit

- `rune_core::task::serve(name, rx, each)`: "Serves `rx` off the UI thread".
  Natively, a named thread waits on `rx`. On the web, Rune drains it after
  each batch of events.
  [task.rs](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/crates/rune-core/src/task.rs#L182-L200).
- `Latest<T>` holds the newest answer with a debounce and a worker pool. The
  app's `poll` hook takes it and returns `true` only when an answer landed,
  "so an idle window draws nothing".
  [latest.rs](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/crates/rune-core/src/latest.rs#L85-L110).
- `Attempt` and `Seq` give fencing tokens for step machines.
  [machine.rs](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/crates/rune-core/src/machine.rs#L49-L62).
- Headless testing is `rune::tooling::headless`: an "Offscreen deterministic
  frame loop" on a fixed virtual clock with `--snap`, `--tree`, `--script`,
  and `--trace`. It is in debug builds, and behind the `tooling` feature in
  release builds. It drives the real GPU renderer offscreen.
  [headless.rs](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/crates/rune/src/tooling/headless.rs#L1),
  [ARCHITECTURE.md](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/ARCHITECTURE.md#L123).
- `rune-headless` is not a test tool. It holds "headless behavioural
  primitives": unstyled WAI-ARIA components.
  [rune-headless lib.rs](https://github.com/anomalyco/rune/blob/c94b13cf170f528b3b860abef1263103f76748cd/crates/rune-headless/src/lib.rs#L1-L7).

**Pick.** Device Center runs the SDK Session driver inside
`task::serve` and publishes `ConnectionState` snapshots through `Latest`.
Approval and pairing screens are step machines with `Attempt`. CI runs
`--tree` and `--script` headless checks, which test the element tree, on
every pull request. Pixel `--snap` checks need a GPU adapter or a software
one (Mesa lavapipe on Linux); run them in a separate job.

## 7. Release and packaging

### 7.1 What Inari ships today

The `edge` release group ships the Agent, Device Center, and a Windows
MSIX, versioned by Tegami (`docs/releases.md`). The MSIX manifest already
declares the Agent as a packaged service with `desktop6:Service`,
`StartAccount="localService"`, and the `packagedServices` restricted
capability (`deploy/windows/AppxManifest.template.xml`). Microsoft requires
Windows 10 1903 or later and the `packagedServices` or
`localSystemServices` capability for that element.
[desktop6:Service](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop6-service).

**Conflict, resolved 2026-12-07 in favour of the service SID.** ADR-0044 pinned the Key Registration pipe owner to LocalSystem,
as Firezone does. The manifest starts the service as LocalService
(`S-1-5-19`), not LocalSystem (`S-1-5-18`). A LocalService token cannot set
a LocalSystem owner. Resolve one of the two before the Key Registration
work: either the manifest uses `localSystem` with the
`localSystemServices` capability, or the ADR pins the owner to the service
SID of `InariAgent`. Also note that every process from the package carries
the same package identity, so a CLI that ships inside the MSIX passes the
`WIN://SYSAPPID` check. That is the ADR-0044 CLI problem in its Windows
form.

### 7.2 cargo-dist

`cargo-dist` 0.34.0 builds archives and shell, PowerShell, Homebrew, npm,
macOS `pkg`, and MSI installers.
[installer backends](https://github.com/axodotdev/cargo-dist/tree/96b686daf95ec7cefa58e1a4a83d3772ccbe4f91/cargo-dist/src/backend/installer).
The MSI path uses WiX v3, and "WiX v4 isn't yet supported".
[msi.md](https://github.com/axodotdev/cargo-dist/blob/96b686daf95ec7cefa58e1a4a83d3772ccbe4f91/book/src/installers/msi.md#L39).
It has no MSIX backend and no service registration. It signs Windows
artifacts only through SSL.com eSigner or Azure Artifact Signing.
[windows.md](https://github.com/axodotdev/cargo-dist/blob/96b686daf95ec7cefa58e1a4a83d3772ccbe4f91/book/src/supplychain-security/signing/windows.md#L1-L13).
It can run `cargo-auditable`, `cargo-cyclonedx`, and GitHub attestations.
[tasks.rs](https://github.com/axodotdev/cargo-dist/blob/96b686daf95ec7cefa58e1a4a83d3772ccbe4f91/cargo-dist/src/tasks.rs#L285-L288),
[supply-chain index](https://github.com/axodotdev/cargo-dist/blob/96b686daf95ec7cefa58e1a4a83d3772ccbe4f91/book/src/supplychain-security/index.md#L18-L41).

Inari's Windows product is a signed MSIX with a packaged service, and its
release process is Tegami. cargo-dist would add a second release owner and
still not build the MSIX. Firezone and Mullvad also hand-roll their
installers (WiX plus sparse MSIX, and NSIS).
[rust-architecture-analogs-research.md §8](rust-architecture-analogs-research.md#8-windows-service-gui-and-packaging).

**Pick.** Keep the hand-rolled pipeline. Add two steps to it.

### 7.3 Supply-chain metadata

- `cargo-auditable` 0.7.8 embeds the dependency list in the binary, so
  `cargo audit bin` and scanners can read it from a shipped executable.
  [cargo-auditable](https://github.com/rust-secure-code/cargo-auditable).
  Build release binaries with `cargo auditable build` (through `mbx`).
- `cargo-cyclonedx` 0.5.10 writes a CycloneDX SBOM per crate. Attach the
  SBOMs of `inari` and Device Center to each release, and sign them with the
  release identity (ADR-0042).
- Use GitHub artifact attestations for the MSIX and the archives.

### 7.4 Reproducible builds

No inspected desktop analog documents bit-for-bit reproducible Rust
binaries. Mullvad documents it for Android only.
[Mullvad Android BuildInstructions](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/android/docs/BuildInstructions.md).
Evidence is thin. The cheap steps are: a pinned toolchain (the workspace
already pins 1.100.1), `--locked`, `--remap-path-prefix` for the source and
registry paths ([rustc book](https://doc.rust-lang.org/rustc/command-line-arguments.html#--remap-path-prefix-remap-source-names-in-output)),
`SOURCE_DATE_EPOCH` ([specification](https://reproducible-builds.org/specs/source-date-epoch/)),
and `/Brepro` for the MSVC linker. Prove it with two CI builds on different
runners and a byte comparison of `inari` before signing. Treat this as a
later step. It does not block the Agent cutover.

---

## Picks per layer

### `contract`

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| `irpc` with `derive` | 1.0.0 | One request enum serves local and remote callers; 1.0 wire is stable | tonic and Protobuf (second stack, ADR-0044) |
| Own `accept` loop + `read_request` + `Authorized<T>` | irpc 1.0.0 | Forces an authorization decision per variant; refusal is a value | `IrohProtocol` (no admission hook) |
| `EndpointHooks::after_handshake` admission | iroh 1.6.0 (from 2026-12-09) | Rejects unknown `EndpointId`s before any ALPN handler | Check only inside handlers (unknown peers can open streams) |
| ALPN `inari/<plane>/<major>` + `with_additional_alpns` | iroh 1.6.0 | Same scheme as `/iroh-bytes/4`; client can offer the previous major | Version field inside messages (irpc has no versioning) |
| `postcard` through irpc | 1.2.0 | irpc's codec; wire spec stable since 1.0 | Direct `postcard` 2.0 rc (pre-release, irpc not on it) |
| Annotated hex wire fixtures per major | none | iroh-blobs pattern; CI catches a wire change | Round-trip tests only (do not catch a format change) |
| Hand-written newtypes with `serde(try_from)` and `Bounded<T, N>` | serde 1.0.229 | Bounds memory at decode, since irpc's 16 MiB limit is fixed | `nutype` 0.8.0 (pre-1.0 proc macro per type) |

### `engine`

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| `handle_*(…, now)` / `poll_effect` / `poll_timeout` | none | Shape shared by noq-proto, Firezone, str0m | One `Input` enum (harder to read with many sources) |
| `jiff::Timestamp` as `now` with a Firezone-style anchor | 1.0.3 (1.1.0 from 2026-12-09) | Persists across restarts; Firezone does the same | `std::time::Instant` (not persistable, panics in wasm) |
| `Persist` effect + `handle_committed` input | none | No reply before durability (ADR-0005, ADR-0013) | Store calls inside the engine (breaks sans-IO) |
| Per-crate `clippy.toml` `disallowed-methods` for clocks | clippy on 1.100.1 | Keeps the core pure by lint | Code review only |
| `proptest` + `test-strategy` `TestOp` harness | 1.12.0, 0.4.5 | noq-proto pattern, no fuzzer infrastructure | turmoil or madsim (no analog uses them; analogs doc) |

### Agent store

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| `rusqlite` with `bundled`, `backup`, `cache` | 0.43.0 | Fixes three use-after-free bugs; one SQLite 3.54.1 everywhere | `sqlx` SQLite (atuin moved its write path off it for per-statement cost) |
| WAL + `synchronous=FULL` + `fullfsync=ON` | SQLite 3.54.1 | "FULL is … durable (ACID) in WAL mode" | Rollback journal with FULL (not durable without EXTRA) |
| `STRICT` tables, integer-millisecond time | SQLite ≥ 3.37 | Type errors fail at write | Loose typing |
| `rusqlite_migration` + SQL hash test | 2.9.0 | `user_version`, one transaction per step, `validate()` | `refinery` 0.10.0 (multi-database, second history table) |
| Own actor thread, bounded channel, batched `Immediate` transactions | tokio 1.54.1 | iroh-blobs metadata actor; atuin `Immediate` | `tokio-rusqlite` 0.10.0 (unbounded channel, no batching) |
| Online backup with `Backup::step` | rusqlite 0.43.0 | Copies a consistent snapshot while writes continue | File copy (unsafe with a live WAL) |
| LazyFS crash test with canary and negative control | LazyFS 0.2.0 | iroh-blobs CI pattern | Simulated Rust file system (does not reach SQLite's VFS) |

### Agent shell (`inari`)

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| `iroh` with `presets::Empty` + aws-lc-rs PQ-only provider | iroh 1.6.0 (from 2026-12-09), rustls 0.23.48 (from 2026-12-10), aws-lc-rs 1.19.0 | ADR-0048; one base builder for three endpoints | `presets::N0` (ring, no ML-KEM) |
| Embedded `iroh-relay` server, `quic: None`, own connection cap | 1.6.0 | Plain `ws://`; `accept_conn_limit` is not implemented | Separate relay process |
| `windows-service` with `Preshutdown` and failure actions | 0.8.1 | Mullvad maintains it; Firezone uses it | Hand-written SCM FFI |
| `sd-notify` with `Type=notify` and watchdog | 0.5.0 | Firezone; pure Rust | `libsystemd` 0.7.2 (larger) |
| launchd plist, no crate | none | Agent is a system daemon | `objc2-service-management` 0.3.2 (`SMAppService` is for app-owned daemons) |
| `interprocess` + Firezone-style `peer_check` per OS, fail closed | 2.4.11 | Portable listener; Firezone logic for `SO_PEERPIDFD` and `WIN://SYSAPPID` | Accept on `ENOPROTOOPT` (Firezone's choice; too weak for admin) |
| `inari driver-worker` subcommand + job object / `PR_SET_PDEATHSIG` | windows-sys 0.101.0, libc 0.2.191 | cargo, uv, and Codex tie child life to the parent | Separate worker executable |
| Linux: `landlock` (deny all) + `seccompiler` allowlist | 0.4.8, 0.5.0 | Codex uses both crates; brokered handles need no paths | bubblewrap (external binary), `extrasafe` 0.5.1 and `birdcage` 0.8.1 (no release since 2024-04) |
| macOS: `/usr/bin/sandbox-exec` with `(deny default)` | none | Codex, after Chromium's policy | `sandbox_init` FFI (same deprecated API, more code) |
| Windows: restricted token, low integrity, job object | windows-sys 0.101.0 | Codex token flags; Chromium broker model | AppContainer first (profile and capability work, no Rust analog) |

### `sdk`

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| Sans-IO Session with `Attempt` fencing | none | Same shape as the engine; Rune fencing rule | Async reconnect loop (untestable timing) |
| `n0-future` in the driver | 0.3.2 | iroh's native and wasm runtime layer | `cfg` per target in Inari code |
| `iroh` default-features off, `tls-ring` plus an Inari X25519MLKEM768 group from `libcrux-ml-kem` 0.0.12 | 1.6.0 | ADR-0047 and ADR-0048; relay-only in the browser; client-side group only | `rustls-rustcrypto` (only `0.1.0-pre.0`); waiting for a provider |
| `wasm-bindgen` pinned with `=`, hand-written JS classes | 0.2.130 | Small surface; CLI must match the library | `tsify` 0.5.8 (one maintainer, exposes wire types to JS) |
| WebCrypto `sign` as a JS callback | `js-sys` 0.3.x | Key stays non-extractable and outside Rust | `web-sys` `SubtleCrypto` in Rust (more features, same result) |
| `wasm-release` profile: `z`, LTO, `panic=abort`, `wasm-opt -Os`, size budget | wasm-opt 0.133.0 | `browser-echo` profile, 1.1 MB gzip baseline | Default release profile |
| `keyring-core` + per-OS stores | 1.1.0 + stores | The `keyring` README directs apps here | `keyring` 4.2.0 wrapper (compatibility layer) |

### Device Center on Rune

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| Rune pinned to one `dev` rev with the workspace `[patch.crates-io]` block | `c94b13c` or later | The only supported way; `check_rune_pins.py` in CI | `rune-ui` `0.0.0-dev.N` snapshots (still need the patch block) |
| `task::serve` for the SDK driver, `Latest` for snapshots | Rune `dev` | Keeps the UI thread free; drops stale results | Tokio runtime on the UI thread |
| Step machines with `Attempt` and `Seq` | Rune `dev` | Fencing for pairing and approval screens | Ad hoc booleans |
| Headless `--tree` and `--script` in CI; `--snap` in a GPU job | Rune `dev`, `tooling` feature | Deterministic virtual clock | Manual screenshots |

### Release

| Pick | Version | Why | Rejected alternative |
| --- | --- | --- | --- |
| Hand-rolled MSIX with packaged service, Tegami releases | existing | Already ships; cargo-dist has no MSIX | `cargo-dist` 0.34.0 (WiX v3 MSI, second release owner) |
| `cargo auditable build` for release binaries | 0.7.8 | Dependency list readable from the executable | No embedded metadata |
| `cargo cyclonedx` SBOM per shipped binary, signed | 0.5.10 | Standard SBOM format | SPDX by hand |
| Reproducibility steps, verified by two builds | toolchain 1.100.1 | Cheap; thin analog evidence | Bit-for-bit claim without a check |
