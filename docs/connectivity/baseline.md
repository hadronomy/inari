# Implementation baseline

**Status:** Stage 0 record. Updated 2026-12-07.

This file records the facts that [stage 0](implementation.md#0-establish-the-implementation-baseline)
needs. Each section names its source and the date of the check.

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

## Still to record

- Every coupled field and setup gate, with its owner and target disposition.
- The Odoo server path and the shipped platform list.
- The first slice and its acceptance scenarios.
