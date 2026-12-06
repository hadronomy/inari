# Rust architecture analogs for Inari

> Supporting research. The [connectivity reference](connectivity/README.md)
> defines the consolidated target. Follow its requirements and implementation
> stages. This note records evidence from other projects. It does not change a
> selected technology.

Checked 2026-12-06. Source inspection only. I did not build or run any project.

## Summary

Five analogs have the same shape as Inari: a privileged service, a user-session
GUI, a CLI, a typed local interface, and a network protocol core. The strongest
transferable findings:

1. **Put the state machine in its own crate with no I/O.** Firezone splits
   `tunnel-proto` (pure state) from `tunnel` (I/O glue). iroh 1.6 builds on
   `noq-proto`, a deterministic QUIC core. Inari can do the same for pairing
   and the Device Work engine.
2. **One owner per fact, one channel per actor.** Mullvad's daemon, Firezone's
   guidelines, and the iroh-blobs store all route state changes through one
   actor that owns the state. The iroh-blobs metadata actor also owns its
   database and groups commands into transactions.
3. **Local IPC security differs widely.** Mullvad lets any local process
   control the daemon and says so in its threat model. Firezone restricts its
   socket to a group and verifies the peer binary path on Linux and the MSIX
   package identity on Windows. Neither uses a key-based identity locally.
4. **Simulation, not a tokio replacement.** No inspected analog uses turmoil or
   madsim. Firezone drives real sans-IO state machines in an in-process
   simulation with AFL++. iroh uses Linux network namespaces (patchbay).
   iroh-blobs uses LazyFS for crash tests.
5. **irpc is Rust-to-Rust and unversioned by design.** Inari must own its
   Contract Major, message limits, and per-request authorization on top of it.

## Inspected revisions

| Project | Commit | Date |
| --- | --- | --- |
| mullvad/mullvadvpn-app | `7290ea8735ae30ee0320255d147d9856037b4720` | 2026-12-04 |
| firezone/firezone | `f52a55df08ed78e006e990405985911709e2bf29` | 2026-12-06 |
| n0-computer/iroh (1.6.0) | `a1947ee205ef9ba41233a14b01896a5a220a2cb3` | 2026-12-04 |
| n0-computer/irpc (1.0.0) | `f62bc7b7d6a7dfad3703c2b346fff55658532768` | 2026-11-20 |
| n0-computer/iroh-blobs | `b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b` | 2026-11-19 |
| n0-computer/noq | `e0086580dd979fc6344e808778cf367db4c71ab4` | 2026-12-04 |
| quinn-rs/quinn | `6d92cde14ee78b23c8dad8932373ecfdfc157bc6` | 2026-12-03 |
| algesten/str0m | `1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7` | 2026-12-05 |
| tokio-rs/turmoil | `7dcc17f00d2dfbbc13319298b0609746e6b62d15` | 2026-12-03 |
| zed-industries/zed | `344bcda06a42124147911e689684d48a8853ef6b` | 2026-12-06 |
| jj-vcs/jj | `6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a` | 2026-12-05 |
| rust-lang/rust-analyzer | `ab4c80c6aaef780c7f046b53bf5ecb54be4715ea` | 2026-12-05 |
| astral-sh/uv | `03d0f8f8fec327067e9295136b3308018d76faee` | 2026-12-04 |
| anomalyco/rune | `a047e5711b0e1c18f5b81edc9cc48850b5ff7caa` | 2026-12-07 |

## 1. Mullvad VPN app

**Crates.** The workspace has about 50 crates in two families. `mullvad-*`
crates hold product logic. `talpid-*` crates hold OS-level tunnel, firewall,
DNS, and routing code. The default build members are only `mullvad-cli`,
`mullvad-daemon`, `mullvad-problem-report`, and `mullvad-version`. [Cargo.toml](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/Cargo.toml#L62)

| Crate | Role |
| --- | --- |
| `mullvad-daemon` | The system service, an actor that owns all state |
| `mullvad-management-interface` | Protobuf, tonic server spawn, and `MullvadProxyClient` |
| `mullvad-types` | Shared domain types for daemon, CLI, and bindings |
| `mullvad-cli` | The `mullvad` binary, a management-interface client |
| `mullvad-paths` | One place for socket, settings, cache, and log paths |
| `mullvad-setup` | Installer helper, for example for the Windows service |
| `talpid-core` | Tunnel state machine and OS integration |
| `talpid-error` | `ErrorExt::display_chain` for error chains |
| `test/test-manager`, `test-runner`, `test-rpc` | VM end-to-end test framework |

**Seam.** The daemon is an actor system. Front-ends send commands over gRPC.
"The servicing of any message must never block any other message." [architecture.md](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/docs/architecture.md#L17-L41).
The gRPC service is thin. `ManagementServiceImpl` holds a `DaemonCommandSender`
and converts each call into a `DaemonCommand` with a oneshot reply. [management_interface.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/management_interface.rs#L57-L58), [`DaemonCommand`](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/lib.rs#L246-L262).
The enum has about 87 variants. The channel is unbounded. [`DaemonCommandSender`](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/lib.rs#L600-L616).
The Electron GUI uses the same proto through `@grpc/grpc-js`. [daemon-rpc.ts](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/desktop/packages/mullvad-vpn/src/main/daemon-rpc.ts).

**Local IPC security.** The socket is `/var/run/mullvad-vpn` or the pipe
`//./pipe/Mullvad VPN`. [rpc_socket.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-paths/src/rpc_socket.rs#L1-L18).
By default the endpoint uses `allow_everyone_create()` and mode `0o766`. An
optional `MULLVAD_MANAGEMENT_SOCKET_GROUP` changes this to a group and `0o760`.
The tonic `ConnectInfo` is `None`, so no handler sees a peer identity. [lib.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-management-interface/src/lib.rs#L165-L240).
The threat model states the result: "Any local process or user can therefore
control the VPN state or extract account credentials." Only browser code is
out of scope. [security.md](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/docs/security.md#L325-L338).
A single-instance check connects to the socket and treats success as "another
daemon runs". [rpc_uniqueness_check.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/rpc_uniqueness_check.rs).

**Settings.** Settings are one JSON file, written through
`mullvad_fs::AtomicFile`. [settings/mod.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/settings/mod.rs#L262-L280).
Migrations go forward only, one module per version. A migration module must
vendor every type it reads, so later code changes cannot break old migrations. [migrations/mod.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/migrations/mod.rs#L1-L32).

**Windows service.** The daemon binary has `RunAsService` and `RegisterService`
modes. [cli.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/cli.rs#L77-L110).
It uses `windows_service::define_windows_service!` and handles `PowerEvent`,
`SessionChange`, and `PRESHUTDOWN`. [system_service.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/system_service.rs#L57-L90).
The Windows installer is NSIS. [installer.nsh](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/dist-assets/windows/installer.nsh).

**Tests.** `test-manager` runs on the host and drives `test-runner` inside guest
VMs over a virtual serial port. `test-rpc` defines that interface. [test/README.md](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/test/README.md#L3-L21).
Tests carry `#[test_function]` attributes with a priority. [account.rs](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/test/test-manager/src/tests/account.rs#L18).

**Copy.** (a) A thin RPC layer that only converts calls into actor commands.
(b) A `*-paths` crate as the one owner of OS locations. (c) Forward-only,
per-version migrations with vendored types. (d) Default workspace members that
build only the shipped binaries.

**Avoid.** The open socket. Inari has an Agent Administrator role, so "any
local process" is not an acceptable policy. Also avoid the unbounded command
channel. Firezone's guidelines require back-pressure (below).

## 2. Firezone

**Crates.** The Rust workspace has about 85 members. Most live under
`libs/connlib/*` (one crate per protocol concern: `snownet`, `tunnel-proto`,
`tunnel`, `dns-over-tcp`, `tun-*` per OS). GUI crates live under
`gui-client/*`. [Cargo.toml](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/Cargo.toml).

| Crate | Role |
| --- | --- |
| `connlib/tunnel-proto` | Sans-IO `ClientState` and `GatewayState` |
| `connlib/tunnel` | I/O shell that re-exports `tunnel-proto` |
| `connlib/snownet` | ICE and WireGuard node with a `poll_*` and `handle_timeout` API |
| `gui-client/ipc-protocol` | Length-delimited JSON IPC over UDS or named pipe, with peer checks |
| `gui-client/client` | Tauri GUI binary and `firezone-client-tunnel` service binary |
| `gui-client/package-identity` | MSIX package family name, shared by GUI, IPC, and WiX |
| `headless-client` | CLI client |
| `client-ffi` | UniFFI bindings for mobile |
| `libs/atomicfs` | Write, fsync, and rename, with mode `0600` |
| `tests/simulation`, `tests/fuzz` | Deterministic simulation and AFL++ harness |

**Sans-IO core.** "This crate contains the pure, side-effect-free state
machines." The I/O shell "depends on and re-exports this crate." [tunnel-proto/lib.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/libs/connlib/tunnel-proto/src/lib.rs#L1-L5).
The guidelines make this a rule. State components have "no IO, no reading of
the clock or the environment, no spawned tasks, no `.await`". `Tunnel` and the
event loops "are glue only". [CODING_GUIDELINES.md](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L174-L188).
Thomas Eizinger explains the design in [sans-IO: The secret to effective Rust for network services](https://www.firezone.dev/blog/sans-io)
(2024-07-02). Every function that needs time "receives an `Instant` parameter
instead of calling `Instant::now` itself."

**Seam.** The GUI sends `ClientMsg` and receives `ServerMsg`. The service sends
`Hello` with settings first. The service owns the protected settings file. [service.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/client/src/service.rs#L57-L120).
Frames are `LengthDelimitedCodec` with `serde_json`. [ipc-protocol/lib.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/lib.rs).
The CLI never talks to the service. It talks to the running GUI. [unix.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/unix.rs#L159-L175).

**Local IPC security.** This is the most complete model found.

- Linux: the socket is `0o660` in a root runtime directory. The installer
  creates a `firezone-client` group. [unix.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/unix.rs#L80-L108), [README](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/README.md).
  Then each connection gets `SO_PEERPIDFD`. The server resolves
  `/proc/<pid>/exe` against compile-time install paths, "so even processes
  running as the same UID as the GUI cannot impersonate it". [peer_check.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/unix/peer_check.rs#L1-L7).
  On kernels without `SO_PEERPIDFD`, it accepts the peer without binary
  verification. [linux.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/unix/peer_check/linux.rs#L61-L73).
  macOS uses a stub.
- Windows: the service pipe owner is pinned to `LocalSystem`. The DACL grants
  read and write only to processes with the Firezone `WIN://SYSAPPID` package
  attribute, and not to `BUILTIN\Administrators`. The client refuses a pipe
  that `LocalSystem` does not own ("possible pipe-squatting attack"). [windows.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/windows.rs#L25-L62), [ownership check](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/windows.rs#L139-L156).
- Test relaxations are keyed to the socket identity, not to a Cargo feature,
  because Cargo unifies features across dev-dependencies. [unix.rs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/ipc-protocol/src/unix.rs#L153-L160).
- The written threat model says the app "Cannot protect against malware
  running with the same permissions as the user". [security.md](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/docs/security.md).

**Conventions.** Use `anyhow` with `.context(...)`. Define a `thiserror` type
only "if a caller matches on it". Handle an error once. Make operations
idempotent. [Error handling](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L100-L118).
"Drive a background task with a single channel and a message enum."
"Respect back-pressure." [Architecture](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L174-L188).
Log levels are strict: sensitive data never above `DEBUG`, per-packet events on
`TRACE`, `WARN` and `ERROR` create Sentry issues. [AGENT.md](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/AGENT.md#L24-L55).

**Tests.** `tests/simulation` runs "the real state machines against simulated
peers on a simulated network and checks them after every transition". A model
(`tunnel_model.rs`) is the reference. The same input and seed give the same run. [simulation/README.md](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/tests/simulation/README.md).
AFL++ drives it. The committed corpus is the regression suite, and CI checks
determinism in fresh processes. [fuzz/README.md](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/tests/fuzz/README.md).
The guidelines say: extend the `tunnel` fuzz target "instead of writing unit
tests that construct `ClientState`". [CODING_GUIDELINES.md](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L145-L162).
At this commit the repository has no `tunnel_test` module. The 2024 blog post
describes a proptest reference state machine. The simulation crate now fills
that role.

**Copy.** (a) The `-proto` and I/O crate split. (b) Time as an input. (c) A
model-checked simulation that drives real state machines. (d) Peer
verification that binds the service to the installed client binary or package.

**Avoid.** JSON over a hand-rolled frame for a contract that other languages
must also speak. Firezone's IPC has only Rust peers.

## 3. n0 application patterns

**iroh-blobs crate layout.** One crate holds `protocol` (wire format), `store`
(memory and file stores), `provider` (serve side), `get` (fetch side, with a
low-level state machine), `api` (client handle), and `net_protocol` (the iroh
`ProtocolHandler`). [lib.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/lib.rs).

**Protocol, actor, handle.** `api::proto::Request` is one enum with
`#[rpc_requests]`. Each variant declares its reply channel, for example
`#[rpc(tx = mpsc::Sender<ListBlobsItem>)]`. [api/proto.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/api/proto.rs#L112-L155).
`Store` wraps `irpc::Client<proto::Request>`. The same handle works in process
or remotely through `Store::connect` and `Store::listen`. [api.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/api.rs#L1-L14).
`BlobsProtocol::new(&store, events)` adapts the store to an iroh `Router`
under an ALPN. [net_protocol.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/net_protocol.rs#L1-L40).

**Store actors.** The file store has a main actor, one entity actor per active
hash, and a metadata actor. "The metadata actor owns the redb database". "It
groups queued commands into read or write transactions." Commits use redb's
default `Durability::Immediate`. [store/fs.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/store/fs.rs#L1-L53).
The store records a machine boot ID. A different boot ID on open means an OS
crash or power loss happened while the store was open. [boot_id.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/store/fs/boot_id.rs).

**irpc 1.0.** Goals: one lightweight API for in-process actors and remote
calls. Non-goals: "Cross language interop", "Any kind of versioning", and
runtimes other than tokio. Transport is noq or iroh streams. Encoding is
length-prefixed postcard. [irpc lib.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/lib.rs#L1-L60).
`MAX_MESSAGE_SIZE` is 16 MiB. [rpc.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/src/rpc.rs#L154).
The 1.0 release commits to the wire format and adds `skip_bad_requests`, which
fails one bad request and keeps the connection. [irpc 1.0 announcement](https://www.iroh.computer/blog/irpc-1-0) (2026-11-10).

**Authorization.** `irpc::iroh::IrohProtocol` has no admission hook. The two
auth examples implement `ProtocolHandler::accept` themselves and call
`read_request`. [auth.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/auth.rs#L131-L145).
`authorized-request.rs` wraps every request in `Authorized<T>`, "so a variant
cannot be added without someone deciding what authorizes it". A refusal "is a
value, not a closed connection". The audience is checked against the
connection's `remote_id()`. [authorized-request.rs](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L1-L22), [accept](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/examples/authorized-request.rs#L443-L450).

**Small apps.** sendme is one `main.rs`. [sendme](https://github.com/n0-computer/sendme/blob/fe29e3454999794bc5ea686cef1ad53d99124a53/src/main.rs).
dumbpipe splits `lib.rs` (ALPN and a fixed handshake) from `main.rs`. [dumbpipe lib.rs](https://github.com/n0-computer/dumbpipe/blob/5ceee5769d39c153ba3a58ecdc68805b20d8e0c3/src/lib.rs).

**Bindings.** iroh-ffi uses UniFFI for Python, Swift, Kotlin, and Node.js. It
binds only the stable iroh 1.0 surface. [iroh-ffi README](https://github.com/n0-computer/iroh-ffi/blob/66a8d619a4d791d458d582f312df6e0ab42bc541/README.md).
iroh compiles for `wasm32-unknown-unknown` with a browser dependency set, and
`clear_ip_transports` does not exist there. [iroh Cargo.toml](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/Cargo.toml#L75-L92), [endpoint.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L509-L522).

**Copy.** (a) One request enum per service, with channel types on each variant.
(b) One handle type that is local or remote. (c) An actor that owns the
database and batches writes. (d) A boot ID for crash detection, which maps to
Agent Boot Identity.

**Avoid.** The default `IrohProtocol` for anything that needs authorization.
Also avoid the 16 MiB default as Inari's message limit.

## 4. Sans-IO protocol cores

- quinn-proto "contains a fully deterministic implementation of QUIC protocol
  logic. It contains no networking code and does not get any relevant
  timestamps from the operating system." [quinn-proto lib.rs](https://github.com/quinn-rs/quinn/blob/6d92cde14ee78b23c8dad8932373ecfdfc157bc6/quinn-proto/src/lib.rs#L1-L13).
  `Connection` exposes `handle_event`, `handle_timeout(now)`, `poll_timeout`,
  `poll_transmit`, and `poll`. [connection/mod.rs](https://github.com/quinn-rs/quinn/blob/6d92cde14ee78b23c8dad8932373ecfdfc157bc6/quinn-proto/src/connection/mod.rs).
- iroh 1.6 depends on `noq`, `noq-proto`, and `noq-udp` 1.6.0. [iroh Cargo.toml](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/Cargo.toml#L44-L46).
  `noq-proto` keeps the same deterministic contract. [noq-proto lib.rs](https://github.com/n0-computer/noq/blob/e0086580dd979fc6344e808778cf367db4c71ab4/noq-proto/src/lib.rs#L1-L5).
- str0m: the `Rtc` instance "has no internal threads or async tasks". Each
  mutation "must be followed by a complete drain of `poll_output` until it
  returns `Output::Timeout`". [str0m README](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/README.md#L5-L12), [run loop](https://github.com/algesten/str0m/blob/1f10ec58aa5dc6e95d135ac2b26cb8678342c7e7/README.md#L110-L130).
- Known costs: a `poll_timeout` that does not advance can busy-loop the event
  loop, and sequential flows need more code than `async`. [Firezone blog](https://www.firezone.dev/blog/sans-io).
- Rune applies the same idea to UI: one `enum State`, one pure
  `step(state, event) -> Effects`, and `Attempt` fencing tokens so that stale
  timers and late replies are ignored. [Rune ARCHITECTURE.md](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/ARCHITECTURE.md#L108-L110).

**When to apply (my judgment from the evidence).** Use sans-IO where the logic
has timers, retries, and several concurrent inputs, and where a bug is a
safety or durability error. In Inari that is pairing (expiry, confirmation,
grant creation), the Session lifecycle (reconnect, Agent Boot Identity change,
resubscribe), and the Device Work engine (admission, leases, Outcome Unknown,
Job Reconciliation). Do not apply it to a Driver's byte I/O or to a plain
request handler. Those have no timers worth simulating.

## 5. Deterministic testing

| Project | Technique | Source |
| --- | --- | --- |
| Firezone | Real sans-IO state in a seeded in-process simulation, AFL++ corpus as regression suite | [simulation](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/tests/simulation/README.md) |
| iroh | `patchbay` virtual topologies in Linux user namespaces for NAT and holepunching | [patchbay.rs](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/tests/patchbay.rs#L1-L23) |
| iroh-blobs | LazyFS drops unsynced writes to simulate power loss. A child-process crash test also runs. | [lazyfs_tests.rs](https://github.com/n0-computer/iroh-blobs/blob/b798eea75b9fdfce3d35c28b6213a67f8c9d8a3b/src/store/fs/lazyfs_tests.rs) |
| Mullvad | VM end-to-end tests on every OS | [test/README.md](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/test/README.md) |

None of Mullvad, Firezone, iroh, irpc, iroh-blobs, or noq declares `turmoil` or
`madsim` in a `Cargo.toml` at the inspected commits. All of them except irpc
declare `proptest`.

turmoil runs many hosts "within a single thread" and injects latency, drops,
partitions, crashes, and torn writes into a simulated network and file system. [turmoil README](https://github.com/tokio-rs/turmoil/blob/7dcc17f00d2dfbbc13319298b0609746e6b62d15/README.md).
madsim replaces tokio and tonic with shims under `--cfg madsim`, and "All
I/O-related interfaces must be mocked". [madsim README](https://github.com/madsim-rs/madsim).
proptest-state-machine runs only sequential state-machine tests. [docs.rs](https://docs.rs/proptest-state-machine/latest/proptest_state_machine/).

Inference: SQLite does its own file I/O through its VFS, not through `std::fs`.
A simulated Rust file system therefore does not reach SQLite writes. LazyFS
works below the process, so it does.

## 6. Large-app organization

**rust-analyzer.** The architecture document names crates as **API Boundary**
or not, and lists **Architecture Invariant** lines per crate. For example,
"`rust-analyzer` is the only crate that knows about LSP and JSON
serialization." [architecture.md](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/docs/book/src/contributing/architecture.md#L227-L250).
Types below `ide` are not serializable by design, because "If a type is
serializable, then it is a part of some IPC boundary." [Serialization](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/docs/book/src/contributing/architecture.md#L505-L520).
A format becomes "de-facto stable" when it gets its first users. [Stability](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/docs/book/src/contributing/architecture.md#L327-L352).
matklad's guidance: keep `ARCHITECTURE.md` short, give a codemap, name
invariants, and do not link files. [ARCHITECTURE.md](https://matklad.github.io/2021/02/06/ARCHITECTURE.md.html) (2021-02-06).

**jj.** `jj-lib` must not talk to the user and "cannot read configuration from
the user's home directory, or from user-specific environment variables". [architecture.md](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/docs/technical/architecture.md#L9-L21).
Storage sits behind backend traits, chosen by a `type` file on disk. [architecture.md](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/docs/technical/architecture.md#L27-L43).
Config layers are an ordered `ConfigSource` enum from `Default` to
`CommandArg`. [config.rs](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/config/src/config.rs#L284-L301).
The CLI reports each value as `AnnotatedValue` with source, file path, and an
overridden flag. [cli/config.rs](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/cli/src/config.rs#L112-L126).
The workspace now has separate `config`, `core`, `frontend`, and backend crates. [Cargo.toml](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/Cargo.toml).

**uv.** 92 flat crates under `crates/`. Each says "This is an internal
component crate of uv". The `uv` crate holds the binary. [uv-cli Cargo.toml](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/crates/uv-cli/Cargo.toml), [CONTRIBUTING.md](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/CONTRIBUTING.md#L219-L226).

**Zed.** About 500 crates under `crates/`. Its agent rules prefer existing
files, ban `mod.rs`, ban `let _ =` on fallible calls, and ask that async
errors reach the UI. [AGENTS.md](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/AGENTS.md).
GPUI state lives in `Entity<T>` on one foreground thread. Background work uses
`cx.background_spawn`, and a dropped `Task` cancels its work. [AGENTS.md, Concurrency](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/AGENTS.md).

**Rune.** Views, layout, and paint run on one thread. Long-lived services run
through `rune::task::serve` on dedicated threads. `rune::Latest` drops stale
results. Every app can run headless for tests. [Rune ARCHITECTURE.md](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/ARCHITECTURE.md#L60-L72), [README](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/README.md).

## 7. Durable local state

| Project | Store | Ownership and durability |
| --- | --- | --- |
| Zed | SQLite through its own `sqlez` on `libsqlite3-sys` | One writer thread per database file, with queued write callbacks |
| iroh-blobs | redb | Metadata actor owns the database and batches commands into transactions |
| Mullvad | One JSON file | `AtomicFile` and forward-only versioned migrations |
| Firezone | Files | `atomicfs`: temp file, fsync, rename, mode `0600` |

Zed sources: [thread_safe_connection.rs](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/crates/sqlez/src/thread_safe_connection.rs#L24-L33), [db.rs pragmas](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/crates/db/src/db.rs#L126-L135).
Production uses `journal_mode=WAL`, `busy_timeout=500`, `synchronous=NORMAL`,
and `foreign_keys=TRUE`. Each `Domain` has a `NAME` and an ordered `MIGRATIONS`
array. A changed past migration fails unless the domain allows it. [domain.rs](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/crates/sqlez/src/domain.rs).
sqlez also classifies migrations as additive or not, so an older app can detect
a schema that it cannot use. [migrations.rs](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/crates/sqlez/src/migrations.rs#L16-L31).
Firezone: [atomicfs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/libs/atomicfs/src/lib.rs#L1-L8).

SQLite documents the tradeoff: WAL with `synchronous=NORMAL` stays consistent,
but a committed transaction "might roll back following a power loss or system
crash". [PRAGMA synchronous](https://www.sqlite.org/pragma.html#pragma_synchronous).
Zed stores editor state, so that loss is acceptable there. Inari stores Device
Work and Output Evidence, so it is not.

No inspected analog uses `sqlx` with SQLite. Inari uses `sqlx` for PostgreSQL
in the Controller today.

## 8. Windows service, GUI, and packaging

| Concern | Mullvad | Firezone |
| --- | --- | --- |
| Service binary | `mullvad-daemon` with `RunAsService`, `RegisterService` | `firezone-client-tunnel` with `install`, `run`, `run-interactive` |
| Service framework | `windows-service` dispatcher | `windows-service` dispatcher |
| GUI | Electron, separate package | Tauri binary from the same crate as the service |
| Installer | NSIS | WiX MSI plus a sparse MSIX for package identity |
| GUI to service trust | None beyond socket mode | Pipe DACL keyed to the MSIX package family |

Firezone sources: [tunnel binary](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/client/src/bin/firezone-client-tunnel.rs#L28-L80), [service install](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/client/src/service/windows.rs#L203-L253), [service.wxs](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/client/win_files/service.wxs), [package-identity](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/gui-client/package-identity/src/lib.rs).
The sparse MSIX exists so that the GUI gets a package identity. The pipe ACL,
toast notifications, and the WiX installer share that identity.

Neither project ships one binary for GUI, CLI, and service. Firezone builds
several binaries from one crate. Mullvad builds separate crates.

## Implications for Inari

| Inari candidate | Evidence | Recommendation |
| --- | --- | --- |
| **Contract crate** | iroh-blobs `api::proto`, rust-analyzer serialization rule, irpc without versioning | One crate holds the request enum, wire types, error codes, ALPN, and Contract Major. Domain types below it stay unserializable. Put the Contract Major in the ALPN, as iroh's `iroh-example/echo/0` does ([docs](https://docs.iroh.computer/protocols/writing-a-protocol.md)). |
| **iroh-only transport** | irpc runs only on noq or iroh streams. iroh supports `wasm32` without IP transports | Feasible for remote Clients and the SDK. Set Inari's own message limit far below 16 MiB. Use `skip_bad_requests` only where a Contract Major permits additive request types. |
| **Authority module** | irpc `Authorized<T>` example, Firezone "give every fact one owner" | Every request variant carries its authorization requirement in the type. Implement `ProtocolHandler::accept` in Inari, read `remote_id()`, and pass a principal to one Authority. Refusal is a typed value. |
| **Device Work engine with Driver seam** | Firezone `-proto` split, quinn and noq `handle_*`/`poll_*`, iroh-blobs metadata actor, SQLite durability note | A sans-IO `engine` crate (admission, leases, state, timers with `now` as input). One actor owns one SQLite connection, batches commands into transactions, and uses `synchronous=FULL`. Drivers sit behind a trait at the I/O shell. Record a boot ID as Agent Boot Identity. |
| **SDK Session** | iroh-blobs `Store` as local or remote handle, str0m drain rule | The Session is a sans-IO reconnect state machine plus a thin tokio driver. PyO3 and WASM bind the Rust SDK. They do not reimplement the wire. iroh-ffi binds only stable surface. |
| **Rune Device Center** | Rune `task::serve`, `Latest`, `step` machines, headless runs, GPUI single-thread model | Run the SDK Session as a Rune service thread. The view reads a snapshot. Model approval and pairing screens as `step` machines with fencing tokens. Use headless rendering in CI. |
| **Local admin over iroh with authorized-keys directory** | No analog does this. Firezone binds to binary or package identity. Mullvad accepts any process. | See below. |
| **Named pipe or Unix socket with peer credentials** | Firezone pipe DACL, owner pin, `SO_PEERPIDFD`, Mullvad group option | This is the only proven pattern for "this OS account or this installed binary" identity. It matches the selected interprocess and Tonic stack. |
| **Single `inari` binary** | Mullvad and Firezone ship separate binaries. Firezone's sparse MSIX keys IPC trust to package identity | Possible with subcommands (`inari agent run`, `inari service install`). A binary-path or package-identity check then admits every subcommand, including the CLI. Firezone pins its service socket to the GUI binary alone and routes the CLI through the GUI. Inari needs a different admission rule for the CLI if it shares one binary. |

### Local admin: iroh keys or OS peer credentials

An authorized-keys directory moves the trust decision to file permissions on
private keys. A local process that can read an administrator key file can act
as that administrator. That is the same level as Firezone's stated limit
("malware running with the same permissions as the user"). It is weaker than
Firezone's Linux binary check and Windows package ACL. Those reject a
same-user process that is not the installed client.

The iroh path has real advantages. One transport, one contract, and one
Authority path serve local and remote Clients. It needs no Windows DACL code.
It works the same on macOS, where Firezone has only a stub. The installer must
create the key with an owner-only mode, write the public key into the Agent's
directory, and the Agent must reject keys in a directory that a non-admin can
write.

The two designs can share the Authority. A local transport reports a principal
from OS credentials. iroh reports a principal from `remote_id()`. The
connectivity reference already requires this ("Local IPC and Iroh each report
a principal to the same authorization service").

### Patterns to copy

1. A `-proto` crate per state machine with no I/O and time as input
   (Firezone, noq).
2. One actor per owned resource, one bounded channel, one message enum
   (Firezone guidelines, iroh-blobs).
3. A thin RPC adapter that converts each call into an actor command (Mullvad).
4. A model-checked, seeded simulation of the real engine, with a committed
   corpus (Firezone). LazyFS crash tests for the SQLite store (iroh-blobs).
5. An `ARCHITECTURE.md` with API Boundary and Architecture Invariant labels
   (rust-analyzer).
6. Config provenance as an annotated value (jj). Inari's current branch already
   reports a source for each setting.

### Avoid

- A socket that any local process can open (Mullvad's documented limit).
- Unbounded command channels.
- `synchronous=NORMAL` for Device Work.
- Test relaxations keyed to Cargo features (Firezone keys them to socket identity).
- A second wire implementation in Python or JavaScript. Bind the Rust SDK.
- turmoil or madsim as the first test investment. No analog depends on them,
  and they do not intercept SQLite file I/O.
