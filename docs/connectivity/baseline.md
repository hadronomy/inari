# Implementation baseline

**Status:** Stage 0 record of 2026-12-07. The dispositions follow the
[security model](security.md) of 2026-12-23.

This file records the facts that the [plan](implementation.md) starts from. Each
section names its source and the date of the check.

## POS browser fleet

Source: read-only SSH to the POS lane and the Agent Host over NetBird on
2026-12-07. No command changed the lane or started a task in the kiosk session.

The fleet is one POS lane. It is a Windows box that drives the till and the
customer display.

| Fact | Value |
| --- | --- |
| Operating system | Windows 11 Enterprise 25H2, build 26200.9974 |
| POS browser | Microsoft Edge 157.0.4341.60, two kiosk windows in `kioskUser0`'s console session |
| Other browser | Google Chrome 158.0.8127.89 is installed. The kiosk does not use it |
| Kiosk launch | `--app=<url> --start-fullscreen` with a separate `--user-data-dir` per window |
| POS origin | `https://odoo.eden.mizonaecologica.es`, which resolves to `10.10.10.240` |
| Name resolution | NetBird DNS at `100.117.255.254` |
| Edge policies | `TranslateEnabled`, `RestoreOnStartup`, `StartupBoostEnabled`, `BrowserSignin`, `ConfigureKeyboardShortcuts`. No Local Network Access policy. No `EdgeUpdate` policy, so Edge updates itself |
| Inari on the lane | No Inari service. The lane is a Client only |
| Network | LAN `192.168.1.40/24` and NetBird `100.117.236.240/16` |

## Agent shape

The production Agent runs on a separate Windows Agent Host, WORKSTATION. The
POS browser therefore uses the **shared Agent Host** shape from
[ADR-0047](../adr/0047-reach-the-agent-from-pos-browsers-through-an-embedded-relay.md),
not the loopback shape.

| Fact | Value |
| --- | --- |
| Operating system | Windows 11 Pro 26H2, build 26300.10075, x64 |
| Package | `Inari.DeviceCenter` 1.20.0.1023, MSIX |
| Agent service | `InariAgent`, running, automatic start, `NT AUTHORITY\LocalService` |
| Service SID | Type unrestricted. `NT SERVICE\InariAgent` is `S-1-5-80-877785118-1935851403-3456091587-835801115-153585758` |
| Agent listener | `0.0.0.0:7310` |
| Network | LAN `10.10.10.54/24`, the Odoo subnet, and NetBird `100.117.217.82/16` |
| Browser | Microsoft Edge 158.0.4370.61, no Edge policies |

The packaged service already carries its own service SID, so the pipe owner in
[ADR-0044](../adr/0044-register-local-administrator-keys-through-the-os.md)
needs no package change.

## What the fleet means for the browser path

Chromium puts both addresses in the `local` address space:

- `10.10.10.240` is in `10.0.0.0/8`.
- `100.117.217.82` is in `100.64.0.0/10`, which Chromium maps to `local` as
  Carrier Grade NAT ([`ip_address_space_util.cc:288`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/services/network/public/cpp/ip_address_space_util.cc#288)).

Local Network Access asks for permission only when a request goes to a less
public space ([`IsLessPublicAddressSpaceLNA`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/services/network/public/cpp/ip_address_space_util.cc#418)).
A `local` page that connects to a `local` Agent does not cross a boundary, so
this fleet needs no Local Network Access prompt and no policy.

The mixed content rule is stricter. An HTTPS page may open `ws://` to the
Agent only when the URL itself shows a local address: an IP literal in a local
range, or a `.local` name ([`IsWebSocketLNAAllowed`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/third_party/blink/renderer/core/loader/mixed_content_checker.cc#257),
[`GetAddressSpaceFromUrl`](https://chromium.googlesource.com/chromium/src/+/ea4e04e94253e186e8cc4f3c62db0b60837dddd9/services/network/public/cpp/ip_address_space_util.cc#460)).
The renderer decides before DNS resolution. A URL such as
`ws://inari-workstation.eden.mizonaecologica.es` is blocked as mixed content.
The Device Binding must name the relay by IP literals, such as
`ws://100.117.217.82:<port>` and `ws://10.10.10.54:<port>`.

A test on WORKSTATION confirmed both rules. A headless Edge 158 with a
temporary profile loaded `https://odoo.eden.mizonaecologica.es/web/login`. The
page then opened two WebSockets to a temporary listener on
`100.117.217.82:47123`:

| URL | Result |
| --- | --- |
| `ws://100.117.217.82:47123/` | Allowed with no prompt. The listener received `GET` with `Upgrade: websocket` and `Origin: https://odoo.eden.mizonaecologica.es`. Edge logged a mixed content warning: "Insecure access is deprecated." |
| `ws://inari-workstation.eden.mizonaecologica.es:47123/` | Blocked before any network traffic: `SecurityError: An insecure WebSocket connection may not be initiated from a page loaded over HTTPS.` |

This answers the first prototype question in the
[browser transport research](../browser-agent-transport-research.md#open-questions-for-the-prototype)
for Edge 158 on this network. The till runs Edge 157, one release earlier;
the browser SDK prototype confirms it there. The warning is the generic Blink
message for an allowed `ws://` connection from an HTTPS page, not a notice that
the exemption ends
([browser transport research](../browser-agent-transport-research.md#deprecation-and-friction-review)).

## Repository and release

Source: `main` at `52f09f5e`, checked on 2026-12-07.

| Fact | Value |
| --- | --- |
| Rust | Toolchain 1.100.1, edition 2024, `rust-version = "1.100"`, resolver 3 |
| Dependency cooldown | Three days in `.cargo/config.toml` and Dependabot |
| Package versions | Agent, Device Center, and print contracts `1.20.0-alpha.14`; Odoo addon `19.0.1.3.0` |
| Local Agent contract | `contracts/local-agent.openapi.json` version `1.20.0a1`, Contract Major 1 |
| Production | Controller chart `0.3.3`; Agent `1.20.0.1023` on WORKSTATION |
| Research revisions | The research notes pin external projects, not this repository. Their Inari claims match `52f09f5e` |

### Shipped platforms

Decided on 2026-12-07. Every stage passes on each row under its real account.

| Artifact | Platform |
| --- | --- |
| Agent service, Device Center, `inari` CLI | Windows x64, packaged as MSIX |
| Controller | `linux/amd64` container image |
| Browser SDK | `wasm32-unknown-unknown` in Chrome and Edge ([ADR-0047](../adr/0047-reach-the-agent-from-pos-browsers-through-an-embedded-relay.md)) |
| Odoo addon | Odoo 19 |

CI also compiles Device Center on Linux and macOS. Those builds keep the code
portable. They are not shipped.

## Odoo server path

Source: `mze-infra` at `83329de` (`docs/inari.md`, `docs/operations.md`), checked on 2026-12-07.

- Odoo 19 runs in K3s, namespace `odoo`, on one Rocky Linux node at
  `10.10.10.240`, with a CloudNativePG database.
- Staff reach `odoo.eden.mizonaecologica.es` through NetBird DNS.
- The Inari addon is a separate signed OCI artifact, pinned by digest. A
  migration Job installs it.
- Odoo signs Pairing Assertions through the non-exportable OpenBao Transit key
  `transit/keys/inari-odoo-pairing-odoo-1`.
- Odoo reads Inventory from the Controller at
  `https://inari.eden.mizonaecologica.es` with an OIDC workload credential
  from OpenBao. ZITADEL is the issuer.
- The Controller reaches the Agent through three Zenoh routers.
  The cutover removes them.

Production state: Inari is installed. Receipt activation stays off until the
Device Test and the Client Pairing complete. Managed dispatch is disabled. The
Agent Endpoint uses a Let's Encrypt certificate for
`inari-workstation.eden.mizonaecologica.es` that an operator copies to the
Agent Host. ADR-0047 removes that certificate.

## Coupled fields and setup gates

Source: `main` at `52f09f5e`. Paths are relative to
`packages/odoo-inari/inari_devices/` unless they start with `crates/` or
`packages/`.

Owners use the roles from the [reference](README.md#component-boundaries). "Remove"
means that the Rust product drops the row. Odoo business fields stay in the Odoo
Device Adapter. The Agent never authorizes on an Odoo field.

### POS browser and Agent

| Field or gate | Current code | Target owner | Disposition |
| --- | --- | --- | --- |
| `inari.agent.endpoint.origin` | `models/pairing.py` | Odoo Device Adapter; the Agent records it in the Client Pairing | Keep |
| `inari.agent.endpoint.endpoint_url`, `certificate_fingerprint` | `models/pairing.py` | The Agent signs its addresses; the Odoo Device Adapter stores the record | Replace with the Agent `EndpointId` and its pkarr record ([rules](security.md#nothing-to-renew-by-hand)) |
| `inari.agent.endpoint.state`, `last_seen_at` | `models/pairing.py` | Odoo Device Adapter | Keep |
| `inari.pairing.assertion`: key thumbprint, origin, Agent, POS configuration, session, Organization, Site, issuer, `jti`, expiry | `models/pairing.py`, `services/pairing_assertions.py` | The Odoo Device Adapter signs a delegation; the Agent checks it | Replace with the `rcan` delegation ([ADR-0052](../adr/0052-connect-odoo-once-and-let-it-delegate.md)) |
| Local token, DPoP, `/auth/*`, `/pairing/v1/*` | `packages/agent/inari/local_api`, `static/src/client_pairing.js` | Agent | Replace with the invitation and the binding proof (ADR-0047, ADR-0052) |
| `pos.config` receipt, cash drawer, scale, and scanner bindings | `models/pos_config.py` | Odoo Device Adapter | Keep. Their endpoint part follows the `endpoint_url` row |
| Device Binding and Binding Revision: `driver_profile_digest`, `normalized_options`, `authorization_digest` | `models/bindings.py` | Odoo Device Adapter | Keep the chosen Device and its options. Remove the digests ([ADR-0053](../adr/0053-drive-printers-directly-in-safe-rust.md)) |
| Print Intent identity: `idempotency_key`, `payload_fingerprint`, `origin_submission_key`, `contract_version` | `models/work.py` | The Odoo Device Adapter builds it; the Agent scopes the Idempotency Key to the Client | Keep. `contract_version` becomes the Contract Major in the ALPN |
| Device Test Result: `signed_result`, `driver_profile_digest`, `pattern_version` | `models/bindings.py`, `packages/agent/inari/device_tests` | The Agent reports Output Evidence; Odoo stores the result | Keep the result. Remove the signature and the digest ([ADR-0055](../adr/0055-trust-the-session-instead-of-signing-each-message.md)) |
| Drawer intents, scale lease, event lease | `/v1/drawer-intents`, `/v1/events/*` | Agent | Change the transport to irpc streams (ADR-0047) |

### Odoo and Controller

| Field or gate | Current code | Target owner | Disposition |
| --- | --- | --- | --- |
| `inari.connection.wizard`: `controller_url`, `organization_uuid`, `issuer_url`, `client_id` | `models/inventory.py` | Odoo Device Adapter | Replace with the settings page that takes an invitation (ADR-0052) |
| `inari.workload.identity` and its OpenBao credential | `models/setup.py`, `services/workload_identity.py`, `services/openbao.py` | None | Remove. Odoo signs with its own `certificate.key` (ADR-0052) |
| Inventory projection: Organization, Site, Agent, Device, Device Capability | `models/projections.py`, `services/inventory.py`, `GET /api/inari/v1/workload/inventory` | The Agent lists its Devices to the settings page | Remove the Controller source. Odoo stores the chosen Devices (ADR-0052) |
| `inari.managed.work`, the Managed Work client, `/api/inari/v1/managed-work/*` | `models/projections.py`, `services/managed_work.py`, `crates/controller/src/managed_gateway` | None | Remove ([ADR-0050](../adr/0050-remove-managed-work.md)) |
| Report Binding, Report Sequence, Report Sequence Document | `models/bindings.py`, `models/reporting.py` | None | Remove (ADR-0050) |
| `inari.webhook.delivery`, `inari.reconciliation.cursor` | `models/recovery.py` | None | Remove (ADR-0050) |
| Controller jobs: `/agents/{agent_id}/jobs`, `/jobs/{job_id}`, cancellation | `crates/controller/src/http/routes/api/inari.rs`, `managed_gateway/jobs.rs` | None | Remove (ADR-0050) |
| `inari.release.set` | `models/setup.py`, `packages/agent` | None | Remove. The Contract Major is in the protocol name |
| Decommission Run, Evidence, Purge Authority | `models/recovery.py`, `packages/agent` purge | None | Remove. Revoke the grant, then uninstall |
| `inari.setup.state`: `state`, `contract_major`, `addon_version`, `controller_url` | `models/setup.py` | Odoo Device Adapter | Replace with one connection state for each Agent |
| `inari.alert` | `models/setup.py` | Odoo Device Adapter | Keep |

### Controller and Agent

| Field or gate | Current code | Target owner | Disposition |
| --- | --- | --- | --- |
| Enrollment and invitations: `/enrollments`, `/invitations/{invitation_id}` | `crates/controller/src/http/routes/api/inari.rs` | Agent | Replace with the invitation of the Agent (ADR-0052) |
| Credential retirement: `/agents/{agent_id}/credential-retirement` | same file | Agent | Replace with Client Grant revocation |
| Zenoh routers, Router policy, step-ca, mTLS identities, the Router acknowledgment in `/readyz` | `crates/controller/src/zenoh`, `managed_gateway/router_policy*.rs` | None | Remove at the cutover |
| Fleet reads and audit: `FleetRead`, `AuditRead` permissions | `crates/controller/src/identity` | Controller | Parked with the Controller (ADR-0052) |
| Managed dispatch in the Python Agent | `packages/agent/inari/gateway`, `spool` | None | Remove with the Python Agent at the cutover (ADR-0050) |

## Shipped browser workflow

Source: `static/src/` at `52f09f5e`.

| Workflow | Modules |
| --- | --- |
| Receipt print | `inari_printer.js`, `pos_printer_patch.js`, `submission_context.js` |
| Preparation print | `preparation_print.js` |
| Cash drawer | `cashbox_patch.js`, `drawer_intent_store.js` |
| Scale | `scale_patch.js`, `device_stream_*.js` |
| Scanner | `scanner_patch.js`, `device_input_adapter.js` |
| Print recovery | `print_recovery.js`, `recovery_dialog.js`, `recovery_store.js` |
| Test receipt | `test_receipt_dialog.js`, `test_receipt_runner.js` |
| Client Pairing | `client_pairing.js`, `client_pairing_dialog.js` |

Offline requirements: the POS keeps printing, opening the drawer, and reading
the scale and scanner with the WAN and Odoo down, until the delegation of the
browser expires. The Odoo POS
service worker serves the cached page and the WASM module. Odoo and the WAN are
not on the device path (ADR-0047).

## First slice

Decided on 2026-12-07: the administration skeleton. Later slices add the native
test print, then the browser receipt.

The `inari` CLI registers its key over the named pipe, connects over loopback
iroh, and reads Agent readiness and events from the Rust Agent service.

| Module | Owns |
| --- | --- |
| `contract` | The `inari/admin/1` ALPN, the administrative request enum (`Readiness`, `Subscribe`), limits |
| `sdk` | The administrative client: key storage, Key Registration, connection, reconnect |
| `inari` | The service host, the Key Registration server, the loopback endpoint, and the `status` command |

The [stage 1 design record](local-administration.md) refines this plan. It adds
the `key-registration` crate and changes the caller example and the CLI key.

Caller example, to refine in stage 1:

```rust
let agent = sdk::admin::connect(AdminOptions::default()).await?;
let readiness = agent.readiness().await?;
let mut events = agent.subscribe(EventFilter::All).await?;
while let Some(event) = events.next().await {
    match event? {
        AdminEvent::Gap { .. } => { /* reread readiness */ }
        other => render(other),
    }
}
```

Data access: the Agent keeps readiness in memory. Key registrations are in
memory in this slice; the CLI registers again on each run. The store owns them
from the native test print slice. The CLI key stays in memory
([ADR-0051](../adr/0051-admit-the-cli-by-elevation-for-one-connection.md)).

Initial resource budgets, measured in stage 1:

| Budget | Value |
| --- | --- |
| Agent resident memory at idle | 40 MiB or less |
| Readiness round trip on loopback, p99 | 50 ms or less |
| Administrative connections | 16 at most |
| Events queued per subscriber | 256, then a `Gap` event |
| Key Registration message | 4 KiB at most, 2 s timeout |

Acceptance scenarios on WORKSTATION:

1. The MSIX installs and starts the Rust Agent service as LocalService. The
   pipe owner is `NT SERVICE\InariAgent`.
2. An Agent Administrator runs `inari status`. It prints Ready, the version,
   and the boot identity within one second.
3. `inari status --watch` shows live events. After a service restart it
   reconnects, shows the new boot identity, and reports the gap.
4. A standard user's `inari status` fails at Key Registration with a typed
   error. A key that is not registered fails at the loopback endpoint.
5. Another process cannot take the pipe name before the Agent. A remote host
   cannot reach the loopback endpoint.
6. A subscriber that stops reading gets a `Gap`, and the Agent stays inside its
   memory budget.

## Existing failures

| Check | Result on `52f09f5e` | Effect on the first slice |
| --- | --- | --- |
| `just lint`, `lint-wasm`, `check-docs`, `check-release`, `check-contracts`, `check-hygiene`, `bun run typecheck` | Pass | None |
| `uvx ty check` | 205 diagnostics in the Python Agent and Odoo addon. CI does not run it | None. The Python Agent leaves at the cutover |
| `inari.setup.state.addon_version` default | `19.0.1.2.0`, while the manifest is `19.0.1.3.0` | None. Fix with the setup gate change |
