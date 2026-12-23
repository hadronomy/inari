# Connectivity redesign

**Status:** Target design for future implementation. Runtime behavior is unchanged.
**Updated:** 2026-12-06.

This is the canonical reference for the connectivity redesign. It records the
selected stack and separates it from remaining technology recommendations.
The [decision record](#decision-record) lists the choices made on 2026-12-06.

| Document | Use |
| --- | --- |
| [Target glossary](CONTEXT.md) | Generic terms and their boundaries |
| [Implementation baseline](baseline.md) | Stage 0 facts: the POS browser fleet and the Agent shape |
| This reference | Requirements, design, technology choices, and open decisions |
| [Implementation guide](implementation.md) | Ordered work with completion criteria |
| [Rust craft standard](rust-craft.md) | API, deep module, data layout, authoring, and stage gates |
| [Research index](#research-index) | Primary sources and alternative designs |

## Authority and status

**Required** marks user requirements and preserved safety rules.
**Selected** marks a technology the user chose for implementation.
**Recommended** marks the baseline to validate before adoption.
**Optional** marks a feature outside the default product.
**Open** marks a decision with a required result in the implementation guide.

The requirements in this reference govern the target redesign. Earlier research
contains the evidence and historical alternatives. Its rollout orders and
candidate lists do not create additional implementation requirements.

[Current architecture](../../ARCHITECTURE.md) describes existing behavior.
Current managed HTTPS, Zenoh, and certificate rules apply to that implementation.
They do not make those services prerequisites for the target default.

The research inspected two different revisions:

- Checkout: `ff7f3132274b415b533e5f7013d487de5bb242d4`.
- Local `main`: `a1c04f5b94e05aaab8f25d77a01f7372e0514e20`.

The checkout has no root `CONTEXT.md`. The inspected `main` glossary defines
several terms through Odoo. The [target glossary](CONTEXT.md) explicitly
generalizes those terms. It does not change the current protocol.

## Required product behavior

- The default installation operates without a Controller.
- Agent owns Devices, authorization, durable Device Work, and execution evidence.
- Device Center remains a user-session application. Agent remains the service.
- Device Center administers Agent locally, including across different OS accounts.
- Device Center registers its transport key once through a peer-checked local channel.
- All Client calls, local and remote, use one typed contract over Iroh.
- Rust is the only Agent language. Browser Clients run the Rust SDK compiled to WebAssembly.
- Inari ships two executables: `inari` (Agent service and CLI) and Device Center.
- Several independent integrations use the same generic device contract concurrently.
- Core contracts and permissions contain no required Odoo business fields.
- Installation and pairing use automatic discovery or explicit invitations, with minimal manual input.
- Saved identity survives restart and network changes. Reconnect does not create another Client Pairing.
- Physical execution keeps precise Output Evidence and Outcome Unknown behavior.
- Each implementation stage must pass the [Rust craft gate](rust-craft.md#stage-completion-gate) before the next stage starts.

The default needs no PostgreSQL, OIDC, step-ca, Zenoh Router, or fleet service.
Remote reachability still needs relay infrastructure where direct connections
fail. A relay provides connectivity, not Device authority or work storage.
The redesign removes Zenoh, step-ca, and HTTPS enrollment. The Controller
pairs with Agent like any other Client.

## Component boundaries

```mermaid
flowchart LR
    center["Device Center"] -.->|once| registration["Key Registration: peer-checked pipe or socket"]
    center --> adminproto["Administrative protocol over loopback Iroh"]
    cli["Local administrative CLI"] --> adminproto
    odoo["Odoo POS Device Adapter with the WebAssembly SDK"] --> relay["Agent's embedded relay over ws://"]
    relay --> network["Generic device protocol"]
    other["Other integrations"] --> network
    network --> remote["Iroh transport"]
    remote --> admission["Pairing and Client Grants"]
    subgraph agent["Rust Agent target"]
        registration --> authority
        adminproto --> authority["Authorization and application services"]
        admission --> authority
        authority --> runtime["Durable Device Work and events"]
        runtime --> drivers["Drivers"]
    end
    drivers --> devices["Devices"]
    fleet["Optional Controller"] -.-> network
```

| Component | Owns | Boundary |
| --- | --- | --- |
| Agent | Identity, grants, Devices, queues, leases, state, events, local audit | Final authority for Device access |
| Device Center | Approval UI, Device Health, diagnostics, service controls | No direct hardware execution |
| SDK | Client identity, connection lifecycle, typed requests, reconciliation | Rust library inside the Client, not another service; compiled to WebAssembly for browser Clients |
| Device Adapter | Business workflow, rendering, external identifiers | Converts application intent into generic Device Work |
| Transport | Connection establishment, authenticated transport identity, byte delivery | No application permission decisions |
| Relay and address lookup | Reachability and forwarding | No grants, Device Work queue, or execution authority |
| Optional Controller | Explicitly delegated fleet policy and coordination | A paired Client with a fleet Client Grant; cannot become a prerequisite for local operation |

Local administration and device operations are distinct method surfaces with
distinct protocol identifiers. Remote Clients cannot acquire local
administrative methods through a device grant. Both surfaces call the same
authorization and runtime services.

Wire types stay in the contract crate and behind the SDK. Drivers and runtime
services use domain types. The composition root wires modules through
constructors, without a dependency injection framework.

## Technology baseline

| Area | Status | Choice and reason |
| --- | --- | --- |
| Network and local transport | Selected | Iroh 1.6 or later: key-based peer identity, direct paths, relay paths, loopback for local administration |
| Typed calls and event streams | Selected | irpc 1.0 over Iroh: one Rust request enum serves in-process and remote callers |
| Wire contract | Selected | One Rust contract crate; the Contract Major is part of each protocol identifier |
| Key Registration channel | Selected | `interprocess` with Tokio: Unix sockets and Windows named pipes with OS peer checks |
| Pairing authority | Required | Agent-owned Client Pairings and bounded Client Grants |
| Identity protection | Recommended | Existing protected secret stores and maintained cryptographic libraries |
| Key exchange | Selected | X25519MLKEM768 only: aws-lc-rs on native targets, a pure-Rust ML-KEM crate in WebAssembly |
| Durable state | Selected | Agent-owned SQLite through `rusqlite`; one actor owns the connection with `synchronous=FULL` |
| Protocol and runtime cores | Recommended | Sans-IO state machines with time as an input, driven by thin Tokio shells |
| Browser Clients | Selected | Rust SDK compiled to WebAssembly; Iroh through a relay embedded in Agent |
| Device Center UI | Selected | Rune, pinned to one `dev` revision |
| Local discovery | Optional | mDNS/DNS-SD for native Clients through Iroh address lookup |
| First-pairing UI | Recommended | App link or QR invitation with explicit local approval; POS browsers pair in a Pairing Window ([ADR-0049](../adr/0049-approve-pos-browser-pairings-in-a-pairing-window.md)) |
| Local diagnostics | Recommended | Structured tracing and a content-free Diagnostics Bundle |

The stack is selected. Implementation includes security and lifecycle
validation, without a transport comparison or adoption experiment.

irpc encodes requests with postcard and opens one stream for each request.
It has no schema evolution or cross-language interoperability by design.
Inari therefore owns these rules:

- A breaking contract change creates a new Contract Major and a new protocol identifier.
- A compatible change only appends request variants. Agent skips unknown requests.
- Browser Clients run the Rust SDK compiled to WebAssembly. No second wire implementation exists.
- Inari sets its own message limit, far below the irpc default of 16 MiB.

Existing OpenAPI, Pydantic, FastAPI, and Progenitor describe the current HTTP
boundary. They are implementation evidence, not a target schema. The Rust
Agent removes them at cutover.

## Protected local administration

Device Center connects automatically under an authorized OS account.
Installation establishes the local access policy. External QR pairing does not
apply to this connection. Agent Administrator rights govern administrative methods.

Local administration has two steps. First, Key Registration binds the Device
Center transport key to an Agent Administrator principal through a local
channel with OS peer checks. Then every administrative call uses the
administrative protocol over a loopback Iroh endpoint. Agent admits only
registered keys to that protocol.

| OS | Key Registration channel and peer checks |
| --- | --- |
| Windows | Named pipe with an explicit DACL, owner pinned to the Agent service SID, remote-client rejection, and first-instance protection; client admitted by its MSIX package identity |
| Linux | Filesystem Unix socket in an Agent-owned directory with group-only access; client binary path checked through `SO_PEERPIDFD` |
| macOS | Filesystem Unix socket in a protected directory; effective peer user identity using macOS semantics |

Both peers establish identity. A socket path or pipe name alone does not prove
Agent identity. A Windows PID alone does not prove a client's security principal.
Windows token capture and impersonation reversion stay in one synchronous scope.
Impersonation never remains active across a Tokio `.await`.

The inspected `interprocess` 2.4.4 source supports custom Windows descriptors,
remote rejection, first-instance protection, and native handle access.
The [local IPC audit](../local-ipc-alternatives-research.md#interprocess-source-audit)
contains the pinned source and OS references. Default Windows pipe permissions
are insufficient for this design. Firezone applies the same peer checks; see
the [analogs research](../rust-architecture-analogs-research.md).

The loopback endpoint binds to a loopback address and uses no relay or address
lookup. Any local process can reach its port, so the registered key is the
admission proof. A process that can read the Device Center private key acts as
that administrator. This is the same limit that Firezone states for malware
under the user's own account.

The CLI shares the `inari` executable with the Agent service. A binary-path or
package-identity check cannot tell them apart, so the CLI needs its own
admission rule.

Connection queues, message sizes, in-flight calls, and subscriber buffers are
bounded. A slow subscriber receives an explicit recovery outcome. Its queue
cannot block Device execution or consume unlimited memory.

## Generic device contract

The contract supports these operation families:

| Family | Required behavior |
| --- | --- |
| Identification | Agent identity, Contract Major, readiness, permitted Devices |
| Capabilities | Device Capabilities, Driver Profile requirements, explicit negotiation |
| Device Work | Client-scoped Idempotency Key, bounds, deadline, durable acceptance, typed rejection |
| State | Authorized execution state and Output Evidence |
| Events | Filtered subscriptions, sequence identity, gaps, snapshot or replay recovery |
| Cancellation | Eligibility and authoritative outcome, independent of RPC cancellation |
| Access | Pairing Request, Client Pairing, Client Grant expiry and revocation |

Exact method names, enums, limits, and framing belong in the wire specification
created during implementation. This reference does not invent a completed API.

RPC deadlines bound a caller's wait. Execution deadlines bound when Agent can
start Device I/O. Expiry and cancellation semantics remain explicit at both boundaries.

Odoo database, company, POS configuration, order, and report fields remain in
the Odoo Device Adapter. Optional external references are opaque to Agent
authorization. A display name or external identifier cannot grant access.

Concurrent integrations have independent grants, content access, event filters,
resource limits, and execution records. Idempotency Keys are scoped to the
approved Client identity. Repeated keys with different work are rejected.

Shared Devices use Agent-owned scheduling. Exclusive Devices use Agent-owned
leases. A revoked integration cannot cancel, observe, or starve another
integration without an explicit permission.

## Pairing, identity, and revocation

Iroh authenticates the connection peer. Pairing is Inari's association and
approval workflow. It can run over a restricted Iroh protocol without another
mandatory pairing service.

The Agent keeps a persistent transport key and a protected application identity.
A Client keeps a durable identity. Their association survives reconnect.
An Endpoint ID or Iroh ticket provides addressing, not a Client Grant.

The preferred model maps a durable application Client identity to its approved
transport identity. Key binding and rotation need a wire-level proof through
maintained libraries. Application identity and transport identity must not
silently become interchangeable during reconnect or key replacement.

### First pairing

| Stage | Required invariant |
| --- | --- |
| Invitation | Agent identity, endpoint hints, expiry, and an unpredictable pairing nonce; no private key or device permission |
| Request | Client proves its proposed identity and requests bounded access |
| Review | Authorized local person sees the Agent, Client fingerprint, requested Devices, permissions, and expiry |
| Approval | Agent persists the exact approved association and grants, then consumes the request atomically |
| Decline or expiry | Request grants no access and cannot be reused |

Pending requests are bounded and short-lived. Unknown peers reach only the
restricted pairing surface during an active pairing window. Normal Device Work
requires an approved Client Grant. Invitation possession alone does not approve it.

App names and discovery results are untrusted labels. Proof binds the request
to the Client key and exact Agent. A comparison code establishes that binding
when the initial channel does not establish Agent identity.

A browser Client pairs like any other Client. Its Iroh transport key lasts one
page session. Its durable identity is a non-exportable WebCrypto key, which
signs a value bound to each connection. An application-supplied origin string
is not proof of identity. Delegated issuers can narrow Agent-approved access only under an explicit policy.
No Odoo assertion issuer or OIDC service is mandatory.

### Saved access and lifecycle

Client Pairing has a saved association with an active or revoked state.
Client Grants have independent scope, expiry, and revocation. A paired Client
with no valid grants receives no Device access.

Revocation rejects further Device Work and closes affected subscriptions and
sessions. It preserves other Clients and durable execution evidence. Work
already accepted follows the runtime's cancellation and safety rules.

A network change triggers address refresh and reconnect. Lost or replaced
identity requires explicit recovery or new pairing. Restoring an old key or
database must not silently restore revoked authority.

Remote revocation reaches an unreachable Agent only after connectivity returns.
Expiry bounds offline permission lifetime. Relay reachability does not change
this authority rule.

## Pairing experience and connection states

| Situation | Preferred user flow |
| --- | --- |
| Installed Device Center | Open the application; Key Registration runs once, then the administrative protocol connects automatically |
| Integration on the Agent Host | Select Connect Inari; an app link opens a bounded Pairing Request for approval |
| Nearby native Client | Select a discovered Agent or scan its QR invitation; approve access |
| Remote or headless Client | Import an invitation; approve locally through Device Center or an authenticated CLI |
| Previously paired Client | Use saved identity; reconnect and reconcile automatically |

Ordinary users enter no port, Agent IP, certificate, Odoo company, or Controller
account. Approval is one deliberate access decision per Client association.
Permission renewal and identity recovery remain explicit operations.

| UI state | Meaning and recovery |
| --- | --- |
| Starting | Agent exists but is not ready; wait for readiness |
| Ready | Authenticated connection and compatible contract are available |
| Access required | New pairing, expired permission, or denied local access needs an explicit action |
| Reconnecting | Saved identity remains valid; retry connection with bounded backoff |
| Agent unavailable | Connection attempts cannot reach Agent; show local service or network recovery |
| Incompatible | Contract negotiation failed; show the required software action |
| Outcome Unknown | Physical completion remains uncertain; reconcile or request an explicit recovery decision |

Transport failure, Device Health, and Device Work outcome are separate states.
The UI does not label startup as failure or relay use as an access error.
Each blocked state identifies one useful next action and retains diagnostics.

## Remote reachability and browser applications

Native Iroh Clients use direct paths when available and relays when required.
Production uses configured managed or self-hosted relays. Public relay policy
is not a production availability contract. Pin Iroh 1.6 or later and require
relay protocol version 3 on endpoints and relays.

A browser cannot open UDP sockets, so a browser Iroh endpoint uses relays only.
Agent therefore embeds an Iroh relay and serves it over plain `ws://` on
loopback or the LAN. The POS page runs the Rust SDK in WebAssembly and dials
the Agent `EndpointId` from its Device Binding through that relay. Iroh QUIC
authenticates Agent end to end, so the path needs no certificate and works
without internet access.

Agent runs a second, relay-only endpoint for browsers. The main endpoint keeps
managed relays, direct paths, and address lookup for native Clients. Both
endpoints call the same Authority.

| Agent shape | Chrome and Edge | Firefox | Safari |
| --- | --- | --- | --- |
| Workstation Agent on `ws://127.0.0.1` | Supported; Local Network Access permission or policy | Supported; Local Network Access prompt | Blocked |
| Shared Agent Host on a LAN address | Supported by IP literal candidates; Local Network Access permission or policy only for a public POS origin | Blocked | Blocked |

The [baseline](baseline.md) records a test of the shared-host cell on the production network.
WebTransport with certificate hashes is the first fallback for the blocked
cells, and a force-installed extension with `inari` as its native messaging
host is the last. Add one only when a customer needs it. The
[browser transport research](../browser-agent-transport-research.md) holds the
evidence, the rejected candidates, and the prototype questions.

mDNS/DNS-SD is optional native discovery. Records contain public identity and
capability hints only. Discovery does not grant access. Address lookup refreshes
endpoint hints without changing the saved trusted Agent identity.

If Agent cannot accept work, the integration retains it or reports unavailable
delivery. A relay does not become a hidden store-and-forward Controller.

## Durability and physical safety

Agent acceptance is durable before a successful acceptance response. A
transport acknowledgement, document transfer, or RPC response does not prove
physical completion.

Lost responses use the same Idempotency Key and Job Reconciliation. Reconnect
does not request another physical output. RPC deadline or cancellation does
not prove that Device I/O stopped. Outcome Unknown remains distinct from Failed.

Agent Boot Identity distinguishes event sequences from separate runtime starts.
Durable state supports authorized snapshot or replay recovery. Ephemeral Device
events use explicit gap behavior and never fabricate missed readings.

Protected keys, grants, revocation, work records, and migration ownership
survive restart. The implementation defines backup and restore behavior before
cutover. The Rust Agent starts with a new store at cutover and imports nothing
from the Python database. Installations run setup and pairing again. The
`rusqlite` store is the only migration owner.

One actor owns the SQLite connection and groups commands into transactions.
Device Work uses `synchronous=FULL`. With `synchronous=NORMAL`, a power loss
can roll back a transaction that Agent already reported as accepted.

## Protected state and diagnostics

| State | Owner and handling |
| --- | --- |
| Agent application and transport private keys | Agent account's protected secret store; explicit key roles and versions |
| Client private key | Client's protected persistent storage |
| Client Pairings and Client Grants | Agent database with scope, expiry, revocation, and approved transport binding |
| Pending Pairing Requests | Bounded nonce records with expiry and consumed state; default invalidates pending requests on restart |
| Device Work and event recovery | Durable Agent state with Client ownership and authoritative execution evidence |
| Endpoint hints and connection details | Public metadata, separate from authorization and private keys |

An OS keyring is one protected-store implementation. A system Agent cannot
depend on a logged-in desktop's credential service. Validate unattended access
under the actual service account before choosing the backend.

Diagnostics Bundle fields include Agent identity, Client fingerprint, Contract
Major, transport, direct or relay path, readiness, and recent failure reasons.
They include Agent Boot Identity and event recovery state where relevant.
Private keys, pairing nonces, bearer credentials, and Device Work content are excluded.

Structured local tracing works without an OpenTelemetry collector. Normal users
see useful recovery actions. Transport and identity detail belongs in support
views instead of mandatory setup fields.

## Optional technologies and exclusions

| Technology | Admission condition |
| --- | --- |
| Zenoh | Removed at cutover; the Controller uses Iroh pairing and the generic contract |
| iceoryx2 | Add only for a measured large-data need and a validated secure memory boundary |
| D-Bus/zbus, XPC, ncalrpc | Add only for a required platform capability that the selected local channels cannot meet |
| Tailcat | Network alternative if Iroh fails a required scenario; validate persistent multi-client use and Go packaging |
| Magic Wormhole | Optional remote short-code bootstrap if QR or invitation links do not meet the workflow |
| Iroh Blobs | Optional large-document transfer after version, binding, access, and retention validation |
| TUF/tough | Optional updater trust where native package updates do not meet release requirements |
| OpenTelemetry | Optional export after local Diagnostics Bundles work without a collector |

These technologies are not an installation checklist. Shared-memory payloads
need safe layouts; ordinary pointer-bearing Rust objects do not satisfy that
requirement. The researched iceoryx2 cross-user limitation excludes its current
development-permission workaround from production.

Direct Tokio, tarpc, Cap’n Proto RPC, NNG, Tonic, and Protobuf remain research
background. They are not alternatives to implement or compare in this plan.
Local and remote calls use irpc over Iroh. Key Registration uses `interprocess`.

`ipc-channel` is unsuitable for the default multi-client service design because
of its unbounded channels and one-shot bootstrap. ZeroMQ ranks below the local
stream baseline for the reviewed Windows and Rust IPC support.

OpenTunnel supplies pairing UX ideas, not persistent Inari authority.
OpenZiti, Tailscale/Headscale, NetBird, Cloudflare Tunnel, zrok, and Pangolin add
coordination or connector prerequisites. They do not define the default product.
CRDTs, gossip, and a broker cannot replace Agent execution authority.

## Decision record

These decisions were made on 2026-12-06, and the CLI admission rule on
2026-12-23. They replace earlier selections in this reference.

| Decision | Choice | Reason |
| --- | --- | --- |
| Transport | Iroh for every Client, local and remote | One identity model and one authorization path; removes Zenoh, step-ca, mTLS, and HTTPS enrollment |
| Typed calls | irpc over Iroh, one Rust contract crate | One request enum for in-process and remote callers; no code generation |
| Local administration | Key Registration over a peer-checked pipe or socket, then the administrative protocol over loopback Iroh ([ADR-0044](../adr/0044-register-local-administrator-keys-through-the-os.md)) | Firezone-grade admission without a second RPC framework and schema |
| CLI admission | An elevated administrator, with a key that lives for one connection ([ADR-0051](../adr/0051-admit-the-cli-by-elevation-for-one-connection.md)) | The CLI shares its executable and package with the service, and a stored key is readable without elevation |
| Browser applications | Rust SDK in WebAssembly through a relay embedded in Agent; extension and native messaging host only on demand ([ADR-0047](../adr/0047-reach-the-agent-from-pos-browsers-through-an-embedded-relay.md)) | Offline LAN printing without local HTTPS; Agent identity pinned by `EndpointId` |
| Post-quantum posture | X25519MLKEM768 only on every endpoint; Ed25519 and ML-DSA-65 on the authority bundle ([ADR-0048](../adr/0048-use-hybrid-post-quantum-key-exchange.md)) | Recorded sessions cannot be decrypted later; no classical downgrade path |
| Controller | Retained as a paired Client with a fleet Client Grant ([ADR-0046](../adr/0046-carry-the-managed-plane-over-iroh.md)) | Keeps fleet features without a separate enrollment plane |
| Managed Work | Removed with Report Bindings and Controller webhooks ([ADR-0050](../adr/0050-remove-managed-work.md)) | Never enabled in production; the POS browser path carries all Device Work |
| Shipped platforms | Windows x64 for Agent, Device Center, and the `inari` CLI; `linux/amd64` for the Controller image; `wasm32` for the browser SDK in Chrome and Edge | The fleet runs Windows only; CI still compiles Device Center on Linux and macOS |
| Data cutover | New store after a POS Drain; no import from the Python database ([ADR-0045](../adr/0045-cut-over-to-the-rust-agent-with-a-fresh-store.md)) | No compatibility code; one re-pairing for each installation |
| Durable state | `rusqlite`, one actor-owned connection, `synchronous=FULL` | Fits a single-writer actor; no analog uses `sqlx` with SQLite |
| Executables | `inari` (service and CLI) and Device Center | Device Center keeps its own identity for peer checks |
| Device Center UI | Rune, pinned to one `dev` revision | Replaces GPUI platform workarounds with framework features |
| Developer experience | The "do now" items in the [DX research](../rust-dx-research.md#do-now) ship with this reference | The first Rust crate starts under the final lints, profiles, and gate |

## Open decisions and required results

| Decision | Required result | Resolve before |
| --- | --- | --- |
| Device Center admission | Package-identity entry in the channel access list, stored or per-connection key, real-account test evidence | Local administration completion |
| Contract rules | Method permissions, Contract Major identifiers, message limits, unknown-request handling | Network implementation |
| Key binding and recovery | Proof format, key roles, rotation and restore rules | Persistent pairing adoption |
| Browser ML-KEM provider | A released pure-Rust X25519MLKEM768 group for `wasm32-unknown-unknown`, measured for size | Browser path release |
| Resource bounds | Measured payloads, finite limits, slow-client outcomes | Release validation |
| Driver cutover | Replacement boundary and working device evidence for each Driver | Runtime cutover |
| Rune revision policy | Owner, update interval, and the headless scenes that gate an update | Device Center migration |
| Production operations | Relay and lookup owners, availability, abuse controls, metadata policy, operating cost | Remote release |

An open decision requires a concrete result, not another candidate list.
Implementation records pinned versions, source dates, and platform results.
Failures require fixes within the selected stack. Replacing a selected technology
requires a new explicit design decision.

## Research index

Evidence dates are 2026-10-08, except the Rust, browser, and post-quantum
notes, which are dated 2026-12-06, and the modern Rust and layer crate notes,
which are dated 2026-12-07. Revalidate changing library and platform facts at adoption. The notes contain no Inari performance benchmark or clean-install proof.

| Subject | Evidence and when to read it |
| --- | --- |
| Current friction and Odoo coupling | [Connection research](../connection-simplification-research.md): before the contract inventory |
| Iroh, Tailcat, overlays, relays | [Network alternatives](../inari-connectivity-alternatives-research.md): before remote transport adoption |
| Pairing, discovery, Python, updates, diagnostics | [Supplementary technologies](../pairing-and-sdk-technologies-research.md): before the relevant feature |
| OS local security and Key Registration | [Local IPC audit](../local-ipc-alternatives-research.md): before Key Registration implementation |
| RPC and messaging alternatives | [RPC candidates](../local-ipc-rpc-candidates-research.md): background for the earlier local stack |
| Analog Rust projects | [Architecture analogs](../rust-architecture-analogs-research.md): before designing a module, the local administration channel, or storage |
| Rust developer experience | [DX research](../rust-dx-research.md): before changing workspace configuration, CI, tests, or packaging |
| Modern Rust language and craft | [Modern Rust research](../rust-modern-craft-research.md): before writing a stage's code, for language features, errors, async, tests, and observability |
| Crates and patterns per layer | [Layer crates research](../rust-layer-crates-research.md): before designing `contract`, `engine`, the store, the Agent shell, `sdk`, or Device Center |
| Browser to Agent transport | [Browser transport research](../browser-agent-transport-research.md): before the browser SDK, the embedded relay, or browser pairing |
| Post-quantum cryptography | [Post-quantum research](../post-quantum-research.md): before configuring an endpoint provider, HPKE, or the authority bundle signature |

Primary sources are linked beside the relevant findings in those notes.
The target design and acceptance rules remain in this directory.
