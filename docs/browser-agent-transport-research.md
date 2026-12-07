# Browser to Agent transport without local HTTPS

> Supporting research. The [connectivity reference](connectivity/README.md)
> defines the consolidated target. This note answers its open decision
> "Browser path and offline needs". It proposes changes to
> [ADR-0008](adr/0008-use-trusted-local-https-for-pos-device-work.md) and
> [ADR-0009](adr/0009-pair-each-pos-browser-with-a-client-key.md). It changes
> no runtime behavior.

**Checked:** 2026-12-06. The [deprecation and friction review](#deprecation-and-friction-review)
was added on 2026-12-07. Sources are pinned to these revisions:

| Source | Revision |
| --- | --- |
| iroh and iroh-relay 1.6.0 | [`9432590`](https://github.com/n0-computer/iroh/tree/9432590936f1bb9b7ad6d3933d5584c0da1478fd) (tag `v1.6.0`) |
| irpc 1.0 | [`f62bc7b`](https://github.com/n0-computer/irpc/tree/f62bc7b7d6a7dfad3703c2b346fff55658532768) |
| iroh-examples | [`6a8cfcd`](https://github.com/n0-computer/iroh-examples/tree/6a8cfcdccc6a633c5608cb25e776cb52fd509dd3) |
| Chromium `main` | [`ea4e04e`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9) |
| Firefox `main` | [`bc2fd94`](https://github.com/mozilla-firefox/firefox/tree/bc2fd94327402b85e44e1b47866d88fd420b0b05) |
| WebKit `main` | [`f208a36`](https://github.com/WebKit/WebKit/tree/f208a36082e5a3c17036d0d820007435d6beebb5) |
| Odoo 19.0 | [`50eedac`](https://github.com/odoo/odoo/tree/50eedac4c4d11070e7840194b1dea75a594eef11) |

Browser `main` branches are ahead of stable releases. A prototype must confirm
each browser fact on the Chrome, Edge, and Firefox versions of the POS fleet.

## Recommendation

**Embed an iroh relay in the Agent. Run iroh, compiled to WebAssembly, in the
POS page. Connect the page to that relay over plain `ws://`. Authenticate the
Agent through iroh QUIC TLS, and authenticate the browser through a
per-connection proof from its non-exportable WebCrypto key.**

The Agent needs no certificate. The WebSocket hop carries only end-to-end
encrypted QUIC packets, so it needs no TLS. The Agent `EndpointId` in the
Device Binding is the Agent identity. Network addresses become hints.

| Shape | Relay URL in the Device Binding | Chrome and Edge | Firefox | Safari |
| --- | --- | --- | --- | --- |
| Workstation Agent | `http://127.0.0.1:<port>/` | Works. `loopback-network` permission. | Works. Firefox LNA prompt. | Blocked |
| Shared Agent Host | `http://<private IPv4>:<port>/`, one for each Agent address | Works. `local-network` permission. | Blocked | Blocked |

Supported POS browsers become Chrome and Edge for both shapes, and Firefox for
the workstation shape. WebTransport with certificate hashes is the first
fallback for the other cells, and a native messaging bridge is the last. Add
one only when a customer needs it.

Today [`agent_client.js`](../packages/odoo-inari/inari_devices/static/src/agent_client.js)
accepts only an exact `https:` Agent Endpoint, and
[`client_pairing.js`](../packages/odoo-inari/inari_devices/static/src/client_pairing.js)
signs one DPoP proof per request with a non-exportable key.

## Browser platform facts

### Mixed content and loopback

The Mixed Content algorithm allows a request when its URL is a potentially
trustworthy URL
([Mixed Content §4.4](https://w3c.github.io/webappsec-mixed-content/#should-block-fetch)).
Secure Contexts makes `127.0.0.0/8` and `::1` potentially trustworthy. It
adds `localhost` only under the let-localhost-be-localhost rules
([Secure Contexts, is origin trustworthy](https://w3c.github.io/webappsec-secure-contexts/#is-origin-trustworthy)).
Use the `127.0.0.1` literal. It needs no name resolution.

| Browser | `ws://127.0.0.1` from an HTTPS page | `ws://<private IP or .local>` from an HTTPS page |
| --- | --- | --- |
| Chromium | Not mixed content: `IsInsecureUrl` returns false for a trustworthy URL ([`mixed_content_checker.cc:275`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/third_party/blink/renderer/core/loader/mixed_content_checker.cc#275)) | Allowed. `IsWebSocketLNAAllowed` skips the mixed content block for a local or loopback target ([`:257`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/third_party/blink/renderer/core/loader/mixed_content_checker.cc#257), [`:819`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/third_party/blink/renderer/core/loader/mixed_content_checker.cc#819)) |
| Firefox | Allowed. `IsPotentiallyTrustworthyLoopbackHost` exempts it ([`WebSocket.cpp:1874`](https://github.com/mozilla-firefox/firefox/blob/bc2fd94327402b85e44e1b47866d88fd420b0b05/dom/websocket/WebSocket.cpp#L1874), [`nsMixedContentBlocker.cpp:221`](https://github.com/mozilla-firefox/firefox/blob/bc2fd94327402b85e44e1b47866d88fd420b0b05/dom/security/nsMixedContentBlocker.cpp#L221)) | `SecurityError`. Only the global `network.websocket.allowInsecureFromHTTPS` preference changes this ([`WebSocket.cpp:1875`](https://github.com/mozilla-firefox/firefox/blob/bc2fd94327402b85e44e1b47866d88fd420b0b05/dom/websocket/WebSocket.cpp#L1875)) |
| WebKit | Blocked. `isMixedContent` uses `SecurityOrigin::isSecure`, which ignores loopback ([`MixedContentChecker.cpp:79`](https://github.com/WebKit/WebKit/blob/f208a36082e5a3c17036d0d820007435d6beebb5/Source/WebCore/loader/MixedContentChecker.cpp#L79), [`SecurityOrigin.cpp:247`](https://github.com/WebKit/WebKit/blob/f208a36082e5a3c17036d0d820007435d6beebb5/Source/WebCore/page/SecurityOrigin.cpp#L247)). WebSocket calls `shouldBlockRequest` with `IsUpgradable::No` ([`WebSocket.cpp:341`](https://github.com/WebKit/WebKit/blob/f208a36082e5a3c17036d0d820007435d6beebb5/Source/WebCore/Modules/websockets/WebSocket.cpp#L341)) | Blocked. The address-space exemption needs `LocalNetworkAccessEnabled`, which defaults to `false` ([`UnifiedWebPreferences.yaml:3943`](https://github.com/WebKit/WebKit/blob/f208a36082e5a3c17036d0d820007435d6beebb5/Source/WTF/Scripts/Preferences/UnifiedWebPreferences.yaml#L3943)) |

An allowed LAN `ws://` in Chromium still marks the page as having run insecure
content. A source comment tracks this defect
([`:823`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/third_party/blink/renderer/core/loader/mixed_content_checker.cc#823)).
Loopback does not have this cost.

### Local Network Access

The [Local Network Access draft](https://wicg.github.io/local-network-access/)
defines `public`, `local`, and `loopback` address spaces. A request from a more
public space to a less public space needs permission. The permission names are
`local-network` and `loopback-network`. The legacy `local-network-access` name
remains an alias
([§2.6](https://wicg.github.io/local-network-access/#permissions)). WebSocket
and WebTransport handshakes use Fetch, so the same check applies
([§3.3](https://wicg.github.io/local-network-access/#integration-with-websockets),
[§3.4](https://wicg.github.io/local-network-access/#integration-with-webtransport)).
A Service Worker request without a Document fails
([§3.1.1](https://wicg.github.io/local-network-access/#fetching)).

Chromium enables LNA checks for WebSockets and WebTransport by default. It
keeps them off for WebRTC
([`features.cc:194-226`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/services/network/public/cpp/features.cc#194)).
A `.local` host and a private IP literal map to the `local` space
([`ip_address_space_util.cc:460`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/services/network/public/cpp/ip_address_space_util.cc#460)).
The shipping intents give Chrome 147 for
[WebSockets](https://groups.google.com/a/chromium.org/g/blink-dev/c/O6GMKt44Ups)
and [WebTransport](https://groups.google.com/a/chromium.org/g/blink-dev/c/OuQArRDHoBg).

Enterprise policy grants the permission ahead of time and removes the prompt.
Chrome 146 adds
[`LoopbackNetworkAllowedForUrls`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/components/policy/resources/templates/policy_definitions/LocalNetworkAccessSettings/LoopbackNetworkAllowedForUrls.yaml)
and [`LocalNetworkAllowedForUrls`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/components/policy/resources/templates/policy_definitions/LocalNetworkAccessSettings/LocalNetworkAllowedForUrls.yaml).
Edge documents the
[loopback](https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/loopbacknetworkallowedforurls)
policy and the legacy
[combined](https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/LocalNetworkAccessAllowedForUrls)
policy.

Firefox enables LNA with blocking and covers WebSockets
([`StaticPrefList.yaml:16382-16420`](https://github.com/mozilla-firefox/firefox/blob/bc2fd94327402b85e44e1b47866d88fd420b0b05/modules/libpref/init/StaticPrefList.yaml#L16382)).
Firefox has no mixed content exemption for private addresses.

### Other browser APIs

- **WebTransport.** The URL must be `https`. A `serverCertificateHashes`
  certificate lives two weeks at most and cannot use RSA
  ([custom certificate requirements](https://w3c.github.io/webtransport/#custom-certificate-requirements)).
  Firefox implements the option
  ([`WebTransport.cpp:241`](https://github.com/mozilla-firefox/firefox/blob/bc2fd94327402b85e44e1b47866d88fd420b0b05/dom/webtransport/api/WebTransport.cpp#L241)).
  WebKit gates WebTransport by platform
  ([`UnifiedWebPreferences.yaml:7933`](https://github.com/WebKit/WebKit/blob/f208a36082e5a3c17036d0d820007435d6beebb5/Source/WTF/Scripts/Preferences/UnifiedWebPreferences.yaml#L7933)).
- **Direct Sockets** carry `[IsolatedContext]`
  ([Direct Sockets](https://wicg.github.io/direct-sockets/)).
- **Native messaging.** Only extension pages and the extension service worker
  call the host. Content scripts relay through the service worker. A host
  message is limited to 1 MB
  ([Chrome](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging),
  [Firefox](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging)).
  Firefox has no
  [`externally_connectable`](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/manifest.json/externally_connectable).
- **WebSocket `Origin`.** A browser must send `Origin` in the handshake
  ([RFC 6455 §4.1](https://www.rfc-editor.org/rfc/rfc6455#section-4.1)). Page
  script cannot change it.

## iroh 1.6 facts

### Browser build

Browsers cannot send UDP. Every browser connection uses a relay, and iroh
publishes no npm package
([iroh browser guide](https://docs.iroh.computer/languages/wasm-browser)).
The browser build compiles out IP transports
([`transports.rs:28`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/socket/transports.rs#L28)).

The browser relay client maps `http` to `ws` and `https` to `wss`
([`client.rs:464-480`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/client.rs#L464)).
**A plain-HTTP relay URL works in the browser build.** Relay protocol v3 signs
the relay URL. Its canonical form accepts `http`, `ws`, IP literals, and
non-default ports
([`relay_url.rs:47`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-base/src/relay_url.rs#L47)).

The browser runs a latency probe with `fetch` to `<relay>/ping`
([`reportgen.rs:817`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/net_report/reportgen.rs#L817)).
The relay answers that probe with `Access-Control-Allow-Origin: *`
([`server.rs:1134`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server.rs#L1134)),
so the cross-origin probe passes CORS.

### Embedded relay

- `RelayConfig.tls = None` serves every relay route over plain HTTP
  ([`server.rs:129`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server.rs#L129)).
  `from_http_listener` takes a pre-bound listener
  ([`:200`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server.rs#L200)).
- `RelayService` embeds into an existing hyper server
  ([`http_server.rs:628`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server/http_server.rs#L628)).
  `relay_urls` enables protocol v3, and `set_relay_urls` replaces the URLs at
  run time
  ([`:705`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server/http_server.rs#L705),
  [`:1270`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server/http_server.rs#L1270)).
- `AccessControl::on_connect` gets the handshake-proved `EndpointId` and the
  WebSocket headers, including `Origin`. `on_disconnect` closes the record
  ([`server.rs:298`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server.rs#L298),
  [`:335`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server.rs#L335)).
- The iroh test `connect_with_relay` connects two native endpoints through an
  in-process relay on `127.0.0.1` with `RelayMode::Custom`
  ([`connection.rs:1592`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint/connection.rs#L1592),
  [`test_utils.rs:51`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/test_utils.rs#L51)).
  The test uses HTTPS. The native client skips TLS for an `http` URL
  ([`client/tls.rs:102`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/client/tls.rs#L102)).
- A relay frame carries the authenticated sender as its source
  ([`server/client.rs:686`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-relay/src/server/client.rs#L686)).
  A relay cannot forward on behalf of another client.

### Keys, exporters, and paths

`SecretKey` wraps an `ed25519_dalek::SigningKey`
([`key.rs:261`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh-base/src/key.rs#L261)).
The TLS handshake signs through the synchronous rustls `Signer::sign`
([`tls/resolver.rs:93`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/tls/resolver.rs#L93)).
WebCrypto `sign` returns a Promise. **A non-exportable WebCrypto key cannot be
the iroh transport key.** The transport key must be raw bytes in WASM memory.

`Connection::export_keying_material` derives RFC 5705 keying material from the
TLS session
([`connection.rs:1115`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint/connection.rs#L1115)).
`Connection::paths` reports the open paths, including relay paths
([`connection.rs:1184`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint/connection.rs#L1184)).

### Custom transports and WebRTC

`Builder::add_custom_transport` is behind `unstable-custom-transports` and
stays in the browser build
([`endpoint.rs:852`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/iroh/src/endpoint.rs#L852)).
[`TRANSPORTS.md`](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/TRANSPORTS.md)
lists only Tor as experimental. The WebRTC scaffold
[iroh#3440](https://github.com/n0-computer/iroh/pull/3440) closed unmerged on
2026-03-30. Maintainers point to custom transports in
[discussion #4024](https://github.com/n0-computer/iroh/discussions/4024).

### irpc and size

irpc CI builds every crate for `wasm32-unknown-unknown`
([`ci.yml:153`](https://github.com/n0-computer/irpc/blob/f62bc7b7d6a7dfad3703c2b346fff55658532768/.github/workflows/ci.yml#L153)).
The same irpc service definition can serve native and browser Clients.

The `browser-echo` release build uses `opt-level = "z"`, LTO, and `wasm-opt -Os`
([`Cargo.toml`](https://github.com/n0-computer/iroh-examples/blob/6a8cfcdccc6a633c5608cb25e776cb52fd509dd3/browser-echo/Cargo.toml),
[`package.json`](https://github.com/n0-computer/iroh-examples/blob/6a8cfcdccc6a633c5608cb25e776cb52fd509dd3/browser-echo/package.json)).
The [deployed module](https://n0-computer.github.io/iroh-examples/main/browser-echo/wasm/browser_echo_bg.wasm)
measured 2,608,331 bytes, or 1,105,576 bytes with gzip, on 2026-12-06.
irpc, postcard, and the Inari contract add to this. A prototype must measure
the Inari module.

## Candidates

| | A. Agent relay over `ws://` | B1. WebTransport with hashes | B2. WebRTC | B3. Local relay hop | C. Native messaging | D. Public DNS certificate | E. IWA and Direct Sockets |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Offline LAN | Yes | Yes | Signaling gap | Yes | Yes | No | Yes |
| Workstation shape | Yes | Yes | Yes | Yes | Yes | Yes | Not for Odoo |
| Shared host shape | Chrome, Edge | Chrome, Edge, Firefox | Unproven | Breaks authority | Yes | Yes | Not for Odoo |
| Firefox | Workstation | Yes | Unproven | Workstation | Yes | Yes | No |
| Safari | No | Unverified | Unproven | No | Separate app | Yes | No |
| Prompt | LNA, or policy | LNA, or policy | None today | LNA, or policy | Extension install | LNA | Install |
| Certificate | None | 14-day self-signed | DTLS fingerprint | None | None | Public CA | None |
| iroh end to end | Yes | Custom transport | Custom transport | No | Yes, native | No | Not relevant |
| Addon cost | WASM asset | WASM and cert hashes | WASM and signaling | WASM | Extension bridge | HTTPS client | Rewrite |

### A. iroh in WASM with the Agent's embedded relay

This candidate meets the brief in Chrome and Edge for both shapes. The page
loads one WASM SDK. The SDK opens a WebSocket to the Agent relay and dials the
pinned Agent `EndpointId` through it. QUIC TLS with raw public keys
authenticates the Agent end to end. Nothing on the path needs a certificate.

The Agent runs a second, relay-only iroh Endpoint for browsers. That endpoint
uses `RelayMode::Custom` with the embedded relay only and clears IP
transports. The main Agent Endpoint keeps managed relays, direct paths, and
address lookup for native Clients. Two endpoints keep the loopback relay out of
the main endpoint's published address. Both endpoints call the same Authority.

The extra hop is two loopback or LAN TCP connections through one relay task.
A full relay queue drops datagrams, and QUIC retransmits them
([1.6.0 changelog](https://github.com/n0-computer/iroh/blob/9432590936f1bb9b7ad6d3933d5584c0da1478fd/CHANGELOG.md)).

### B1. WebTransport with `serverCertificateHashes`

This is the only browser-only path from Firefox to a shared host. iroh has no
WebTransport server, so the Agent needs an HTTP/3 stack beside iroh, and iroh
can use it only as a custom transport. Each certificate lives two weeks at
most, but the Agent can make a series of certificates in advance and the
Device Binding can carry all their hashes, so a long outage does not break the
path. Chrome applies LNA as in A. B1 is the first fallback, built on demand.

### B2. WebRTC data channels

Offline signaling needs a local channel, which A already provides. iroh has no
WebRTC transport. Chromium has a disabled LNA flag for WebRTC, so a prompt can
arrive later. Reject B2.

### B3. Local relay hop on each workstation

A relay forwards a frame only as its authenticated sender, so a workstation
relay cannot forward browser packets to the shared Agent. A helper that
re-originates the connection breaks the channel binding and becomes a second
Authority. Reject B3. A workstation with `inari` installed uses the
workstation shape.

### C. Extension and native messaging host

A force-installed extension relays page messages to `inari` as a native
messaging host. The host speaks irpc over native iroh to any Agent. It works
offline in every shape and in Firefox, with no LNA prompt and no WASM. It costs
one extension per browser family, a force-install policy, a host registration
on each workstation, broad host permission for customer Odoo origins, and
chunked receipt images under the 1 MB limit. The extension `sender.origin`
check replaces the WebSocket `Origin` check. C is the runner-up.

### D and E

**D.** A public name for a private address needs DNS during an outage, and a
public certificate needs online renewal. It is still HTTPS, and LNA still
applies to the resolved address. Reject D.
**E.** Direct Sockets need an isolated context. The Odoo page is not one.
Reject E.

## Identity binding

The durable identity stays the ADR-0009 key: a non-exportable WebCrypto
Ed25519 key in IndexedDB
([WebCrypto Ed25519](https://w3c.github.io/webcrypto/#ed25519)). The iroh
transport key becomes ephemeral. The SDK generates it in WASM memory for each
page session and never stores it.

```mermaid
sequenceDiagram
    participant P as POS page (WASM SDK)
    participant R as Agent relay
    participant A as Agent browser Endpoint
    participant Z as Agent Authority
    P->>R: WebSocket upgrade, Origin header, relay handshake as E
    R->>Z: on_connect(E, Origin): record E -> Origin
    P->>A: QUIC TLS over relay, ALPN inari/pos/<major>, pinned Agent id
    Note over P,A: Both derive K = exporter("EXPORTER-inari-client-binding",<br/>context = Agent id || E || ALPN)
    P->>P: sig = WebCrypto.sign(client key, "inari-client-binding-v1" || K)
    P->>A: Bind { pairing_id, sig }
    A->>Z: verify sig with paired key, Origin of E, relay path, Client Grant
    Z-->>A: session principal = Client Pairing
    A-->>P: Bound { grant expiry, Agent Boot Identity }
```

The proof binds the durable key to one TLS session, so a captured proof fails
on another connection. It replaces DPoP, access tokens, nonces, the `jti`
cache, and the clock-offset retry. The Agent accepts the bind only when the
signature verifies with the paired key, the relay recorded the paired `Origin`
for `E`, `Connection::paths` shows only the embedded relay, and the Client
Grant is active within ADR-0014 limits. It checks the grant on each request and
closes the connection on revocation or expiry. A native process can forge
`Origin`, as it can against HTTPS today. The key proof stays the authority.

## Pairing flow

Pairing keeps the ADR-0009 roles. It runs on the same connection through a
restricted pairing method set. An unbound connection reaches only that set.

```mermaid
sequenceDiagram
    participant P as POS page (WASM SDK)
    participant O as Odoo
    participant A as Agent
    participant D as Device Center
    P->>A: connect, ALPN inari/pair/<major>
    P->>A: PairingRequest { public JWK, binding scope, sig over K }
    A-->>P: request_id, expiry (10 min)
    P->>O: request Pairing Assertion (thumbprint, Agent id, scope)
    O-->>P: signed Pairing Assertion
    P->>A: attach assertion
    Note over A: Pairing Window open (ADR-0049)
    A->>A: verify assertion, origin, Agent id, not 0-RTT
    A-->>P: Client Pairing and Client Grant
```

A Device Manager opens the Pairing Window in Device Center or in Odoo before or
during the request. A pending request is approved when a window opens. The
ADR-0009 Controller and Odoo outage rules stay unchanged.

## Per-shape flow

```mermaid
flowchart LR
    subgraph ws["POS workstation"]
        page["Odoo POS page<br/>WASM inari SDK<br/>WebCrypto key in IndexedDB"]
    end
    subgraph host["Agent Host (same workstation or shared)"]
        relay["Embedded iroh relay<br/>http, no TLS<br/>AccessControl: Origin"]
        bep["Browser Endpoint<br/>relay-only"]
        mep["Main Endpoint<br/>native Clients"]
        auth["Authority<br/>Pairings, Grants, Device Work"]
        center["Device Center"]
    end
    page -- "ws://127.0.0.1:port or ws://host-ip:port" --> relay
    relay --> bep
    bep --> auth
    mep --> auth
    center -- "local IPC" --> auth
```

**Workstation Agent.** The Device Binding carries the browser Endpoint id and
`http://127.0.0.1:<port>/`. The page needs `loopback-network` permission once
per origin and profile, or the loopback policy. The path stays on the machine.

**Shared Agent Host.** The binding carries one relay URL for each local IP
literal of the Agent. The page needs `local-network` permission, or the local
policy. The Agent opens a LAN listener only in this role. The relay admits the
Agent endpoint and browsers with a paired or pending `Origin`. A wrong address
fails safe, because QUIC TLS checks the pinned id, so the ADR-0008 raw IP ban
has no reason left. On an address change the Agent calls `set_relay_urls` and
reports the new set to the Controller, which updates the Device Binding. The
SDK opens all candidates at once and caches the first that answers.

**Offline.** The Odoo 19 POS service worker caches every same-origin `GET`
network-first and serves the cache on failure
([`service_worker.js`](https://github.com/odoo/odoo/blob/50eedac4c4d11070e7840194b1dea75a594eef11/addons/point_of_sale/static/src/app/service_worker.js)).
It caches the WASM module from the addon's static path after the first load.
The binding and key stay in IndexedDB. The page owns the WebSocket, because LNA
fails Service Worker requests. The WAN and Odoo are not on the device path.

## Browser SDK build and shipping

- Build the SDK crate for native and `wasm32-unknown-unknown` with
  `iroh = { default-features = false, features = ["tls-ring"] }`, `irpc`, and
  the Inari contract crate. Bind it with `wasm-bindgen --target web`.
- WASM exposes the ADR-0016 interface (`preflight`, `submit`, `subscribe`).
  JavaScript keeps the Odoo patches and the WebCrypto `sign` callback.
- The ALPN carries the Contract Major, for example `inari/pos/1`. irpc has no
  versioning, so the Agent serves the current and previous ALPN. The signed
  Release Set ships the addon WASM and the Agent together.
- Ship the module in `inari_devices/static/lib/` as `application/wasm`.
- The ADR-0009 CSP adds `'wasm-unsafe-eval'` to `script-src`
  ([CSP3](https://w3c.github.io/webappsec-csp/#grammardef-wasm-unsafe-eval))
  and the relay origins to `connect-src`.
- Start with one endpoint per POS tab. One `SharedWorker` endpoint is a later
  option.

## What Device Center provisions

| Item | Today | Proposed |
| --- | --- | --- |
| Local CA trust in the OS store | Required | Removed |
| Agent local-server certificate, 30 days | Required | Removed |
| Signed mDNS record for browsers | Required | Removed for browsers. Native Clients can keep mDNS lookup. |
| Agent browser Endpoint key | None | Agent secret store, separate key role |
| Embedded relay listener | None | Loopback; LAN in the shared role |
| Browser LNA policy | Chrome LNA prompt | `LoopbackNetworkAllowedForUrls` or `LocalNetworkAllowedForUrls` for the paired origin. Never `LocalNetworkAccessRestrictionsTemporaryOptOut` |
| Device Binding data | HTTPS Agent Endpoint | Browser Endpoint id and relay URL hints |

## ADR effects

- **[ADR-0008](adr/0008-use-trusted-local-https-for-pos-device-work.md):
  superseded.** Local HTTPS, its certificate, browser mDNS, and the raw IP ban
  go. "The Device Binding selects the exact Agent" stays, enforced by the
  pinned `EndpointId`.
- **[ADR-0009](adr/0009-pair-each-pos-browser-with-a-client-key.md): partly
  superseded.** Keep the key, Pairing Assertion, Device Center approval,
  phrase, 10-minute expiry, exact origin, and CSP. The binding proof replaces
  access tokens, DPoP, nonces, `jti`, the `htu` and `Host` rules, and clock
  offsets.
- **[ADR-0016](adr/0016-use-one-deep-pos-device-module.md): transport parts
  change.** The deep module stays. SSE, multipart, RFC 9457, and OpenAPI become
  irpc streams and typed errors. Agent-issued leases stay.
- **[ADR-0010](adr/0010-make-the-agent-the-print-job-authority.md),
  [0013](adr/0013-require-local-print-idempotency.md),
  [0014](adr/0014-limit-offline-client-trust.md): unchanged.**
- **[CONTEXT.md](../CONTEXT.md):** Agent Endpoint and Local Agent Interface
  name HTTPS today. Both need new definitions.

## Hard blockers

1. **Safari.** WebKit blocks loopback and LAN `ws://` from HTTPS. Safari needs
   a native app with a web extension.
2. **Firefox shared host.** LAN `ws://` from HTTPS throws `SecurityError`. Use
   C or B1.
3. **iroh key in WebCrypto.** The iroh TLS signer is synchronous and needs raw
   key bytes. The transport key is ephemeral; the binding proof carries the
   durable identity.
4. **Service Worker.** LNA fails Service Worker requests. A page or another
   worker owns the connection.
5. **Chrome security indicator.** LAN `ws://` marks insecure content.
   Loopback does not.

## Deprecation and friction review

Checked on 2026-12-07 after the [baseline](connectivity/baseline.md) test showed
a console warning on the allowed `ws://` connection.

### The warning

Edge printed "This endpoint should be available via WSS. Insecure access is
deprecated." Blink builds that text in
`MixedContentChecker::CreateConsoleMessageAboutWebSocket` for every allowed
`ws://` connection from an HTTPS page, whatever the reason it is allowed
([`mixed_content_checker.cc`](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/third_party/blink/renderer/core/loader/mixed_content_checker.cc)).
The same string is in Blink forks from before Local Network Access, for example
[nwjs/blink `MixedContentChecker.cpp`](https://github.com/nwjs/blink/blob/nw12/Source/core/loader/MixedContentChecker.cpp).
It is not a notice about the LNA exemption.

The exemption itself is current:

- `IsWebSocketLNAAllowed` allows the connection only when the
  `LocalNetworkAccessChecks` and `LocalNetworkAccessChecksWebSockets` features
  are on. Without them, Chromium blocks the connection. The baseline test
  passed, so Edge 158 has both on.
- [Chrome's Local Network Access guide](https://developer.chrome.com/docs/modern-web-guidance/guides/security/local-network-access),
  revised in October 2026
  ([modern-web-guidance-src#1727](https://github.com/GoogleChrome/modern-web-guidance-src/pull/1727)),
  says "`ws://` connections initiated from an `https://` page are exempted from
  Mixed Content blocking" for a private or loopback IP literal, `localhost`, or
  a `.local` name. It sends a custom DNS name to `wss://`. It names
  WebTransport `serverCertificateHashes` for local self-signed certificates.
- The [Local Network Access draft](https://wicg.github.io/local-network-access/)
  states as a non-goal: "This spec does not attempt to make it easier to use
  HTTPS connections on local network devices." Its `targetAddressSpace` option
  exists for `fetch` only. The guide PR records that a `WebSocketInit` option
  is not in stable Chromium, so WebSocket uses the URL host.
- Chromium still marks the page as having run insecure content
  ([crbug.com/546013423](https://crbug.com/546013423) tracks this). A kiosk
  window has no address bar, so the user does not see it.

No primary source plans to remove the exemption. The PNA preflight headers are
the deprecated part, and Inari does not use them.

### What Odoo 19 does

Odoo 19 reaches its own IoT system in three ways
([`odoo/odoo` 19.0 `c9f5f4c`](https://github.com/odoo/odoo/tree/c9f5f4c/addons/iot_base)):

- **LNA.** `formatEndpoint` turns the `a-b-c-d` host into the raw IP and
  `post` calls `fetch` over `http:` with `targetAddressSpace: "local"`
  ([`http.js`](https://github.com/odoo/odoo/blob/c9f5f4c/addons/iot_base/static/src/network_utils/http.js)).
  This is path A without iroh.
- **Public certificate.** The box asks `odoo.com` for a certificate for a name
  under `odoo-iot.com`
  ([`certificate.py`](https://github.com/odoo/odoo/blob/c9f5f4c/addons/iot_drivers/tools/certificate.py)).
  The [IoT HTTPS documentation](https://www.odoo.com/documentation/saas-18.4/applications/general/iot/iot_advanced/https_certificate_iot.html)
  lists DNS failures and blocked certificate requests as common problems.
- **WebRTC.** The box answers a data channel offer that arrives through the
  Odoo server WebSocket
  ([`webrtc_client.py`](https://github.com/odoo/odoo/blob/c9f5f4c/addons/iot_drivers/webrtc_client.py),
  [`websocket_client.py`](https://github.com/odoo/odoo/blob/c9f5f4c/addons/iot_drivers/websocket_client.py)).
  The signal needs the Odoo server, so it fails with the WAN.

### Enterprise policy

`LocalNetworkAllowedForUrls` (Chrome 146+) is the long-term allowlist.
`LocalNetworkAccessRestrictionsTemporaryOptOut` "is temporary, and will be
removed after M163"
([policy definition](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/components/policy/resources/templates/policy_definitions/LocalNetworkAccessSettings/LocalNetworkAccessRestrictionsTemporaryOptOut.yaml)).

### Hybrid key exchange in WASM

No released rustls provider gives X25519MLKEM768 on `wasm32-unknown-unknown`:
`rustls-rustcrypto` has only `0.1.0-pre.0` (2026-11-09), and aws-lc-rs does
not build for that target. rustls exposes the extension point:
`SupportedKxGroup::start`, `ActiveKeyExchange::complete`, `pub_key`, and
`hybrid_component` (rustls 0.23.46 `src/crypto/mod.rs`). The browser is the TLS
client, so it needs only `start` and `complete`. `libcrux-ml-kem` 0.0.12 has
portable and `simd128` builds. [ADR-0048](adr/0048-use-hybrid-post-quantum-key-exchange.md)
records the choice.

### Friction found

| Friction | Change |
| --- | --- |
| A person approves each browser in Device Center on the Agent Host, which is often another machine | Pairing Window ([ADR-0049](adr/0049-approve-pos-browser-pairings-in-a-pairing-window.md)) |
| Each kiosk window with its own `--user-data-dir` is a separate pairing | Covered by the same window |
| One relay address and a DHCP reservation | The Agent reports every local IP literal; the SDK tries all of them |
| `.local` resolution on Windows | Removed from the Device Binding |
| An LNA prompt if the Odoo origin moves to a public host | `LocalNetworkAllowedForUrls` as fleet policy |

## Open questions for the prototype

1. On fleet Chrome and Edge, does LAN `ws://` from the Odoo origin pass mixed
   content with a `local-network` prompt, and does the policy remove it?
2. Does `ws://127.0.0.1` prompt for `loopback-network`, and does the policy
   remove it?
3. Does an iroh 1.6 WASM endpoint pass relay v3 and `/ping` against
   `http://127.0.0.1:<port>/`, and reconnect after an Agent restart?
4. Does `export_keying_material` give equal bytes in WASM and native code?
5. Does the relay `Origin` record reach the browser Endpoint before the first
   bind request?
6. What are the Inari WASM size, gzip size, and cold start on a POS machine?
7. What latency and throughput does a receipt image get over the relay hop?
8. How long does the SDK take to race the relay candidates when one address
   does not answer?
9. Can Firefox enterprise policy pre-grant its loopback LNA prompt?
10. Does a `SharedWorker` pass LNA in Chrome and Firefox?
