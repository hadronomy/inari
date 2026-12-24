# Implement the connectivity redesign

**Status:** Stage 1 is built and merged. Stage 2 is next.
**Updated:** 2026-12-23.

Read [the target glossary](CONTEXT.md), [reference](README.md),
[security model](security.md), and [Rust craft standard](rust-craft.md) first.
This document is not authorization to deploy, publish, or replace a live service.

## How the plan works

Each stage gives a person something that works, from the screen to the paper. No
stage builds a layer that waits for a later stage to use it. The riskiest
questions come first, because their answers can change the design.

| Stage | What works at the end | Main risk it removes |
| --- | --- | --- |
| [1](#1-local-administration) | `inari status` | The service and its accounts on Windows |
| [2](#2-reach-the-agent-from-the-browser) | A POS page talks to the Agent | Browser network and key exchange rules |
| [3](#3-print-a-test-receipt) | `inari test-print POS-80` | USB printing without a driver |
| [4](#4-print-a-pos-receipt) | A sale in Odoo prints | Access, renewal, and recovery |
| [5](#5-drawer-scale-and-scanner) | The full till works | Live Device streams |
| [6](#6-device-center) | The desktop app on Rune | The user interface framework |
| [7](#7-replace-the-python-agent) | The shop runs on Rust only | The real installation |

The Python Agent serves the shop until stage 7. Stages 2 to 6 do not change it,
apart from the defects that the shop reports.

### Rules for each stage

1. Write the design record first: the caller example, the types, the owner of
   each state, the limits, and the acceptance scenarios.
2. Build the smallest version that works from end to end. Then add to it.
3. Run the acceptance scenarios on each [shipped platform](baseline.md#shipped-platforms)
   under its real account.
4. Pass the [craft gate](rust-craft.md#stage-completion-gate).
5. Write the results in the design record. Mark a scenario that did not run as
   not run. An unavailable host or Device keeps the stage open.

Start from the picks in the [layer crates research](../rust-layer-crates-research.md)
and the [modern Rust research](../rust-modern-craft-research.md). A stage that
changes a pick records the evidence. A check that needs WORKSTATION or the POS
lane needs approval from their owner each time.

Stage 0 recorded the facts about the shop, the hosts, and the current code. The
[baseline](baseline.md) holds them.

## 1. Local administration

**Works at the end:** An administrator runs `inari status` and sees the live state
of the Agent. The [design record](local-administration.md) has the results.

**Open:** One check on a desktop with UAC, during the same visit to WORKSTATION as
the printing test of stage 3. Device Center admission moved to stage 6, where its
first user is. The production package moved to stage 7.

## 2. Reach the Agent from the browser

**Works at the end:** An HTTPS page in Edge calls `readiness` on an Agent on
another computer, and the call has no certificate and no prompt.

### Build in stage 2

1. The relay inside the Agent, on `ws://` with an IP address. It admits only known
   origins.
2. The SDK compiled to WebAssembly, with the X25519MLKEM768 key exchange.
3. A page that connects, calls `readiness`, and reconnects.
4. The browser key that signs a value from the TLS session.

Read the [browser transport research](../browser-agent-transport-research.md) first.

### Prove in stage 2

- The page connects in the Edge version of the till, from the origin of Odoo.
- The session uses X25519MLKEM768. A classical client fails.
- The page reconnects after an Agent restart and after a changed address.
- The internet connection is off during the test.
- The size, load time, and round trip of the SDK are measured and get a budget.
- A page from another origin and a signature from another session both fail.

**If the key exchange has no usable WebAssembly provider,** stop and change
[ADR-0048](../adr/0048-use-hybrid-post-quantum-key-exchange.md) first. If Edge
blocks the connection, use the first fallback in
[ADR-0047](../adr/0047-reach-the-agent-from-pos-browsers-through-an-embedded-relay.md).

## 3. Print a test receipt

**Works at the end:** `inari devices` finds `POS-80` without setup, and
`inari test-print POS-80` prints the INARI check receipt.

### Before stage 3

Run the [hardware test](security.md#prove-this-first) with a small temporary
program. Its result chooses between direct USB and the print queue
([ADR-0053](../adr/0053-drive-printers-directly-in-safe-rust.md)). It can run at
any time before this stage.

### Build in stage 3

1. The `engine` crate: accept, schedule, run, and finish Device Work. It does no
   I/O, and time is an input.
2. The store: one actor owns SQLite with `synchronous=FULL`. One transaction
   accepts the work and its raster.
3. The printer Driver for USB and TCP, with a deadline on each write.
4. The raster step in the SDK. The same image always gives the same dots.
5. `inari devices` and `inari test-print`.

The test receipts are the two that exist: the INARI check with accents, Code 128,
and QR, and the full MIZONA sample
([current behavior](../printer-test-receipts.md)).

### Prove in stage 3

- Both receipts print from end to end, and a phone reads each code.
- With the printer off, the cover open, or no paper, the command gives the true
  reason within its deadline.
- Power loss at each step of a print gives Printed, Failed, or Outcome Unknown,
  and never a second copy.
- A repeated Idempotency Key prints once. A repeated key with other content fails.
- A full queue refuses new work with a typed error.

## 4. Print a POS receipt

**Works at the end:** An administrator runs `inari invite odoo` and pastes the
result in Odoo. A cashier completes a sale and the receipt prints. The Controller
has no part in it.

### Build in stage 4

1. Invitations and Client Grants, with `inari invite`, `inari clients`, and
   `inari revoke`.
2. The `rcan` delegation: Odoo signs it, and the Agent checks it. Shared fixtures
   test the Python and the Rust side.
3. [Automatic renewal](security.md#nothing-to-renew-by-hand) of the delegation
   and of the Agent addresses.
4. The Odoo settings page, the browser SDK in the POS, and the receipt print.
5. Reconciliation after a lost reply, a page reload, or an Agent restart.

### Prove in stage 4

- From a clean Odoo and Agent to the first receipt: one command, one paste, one
  choice of printer. Record the time.
- A new till prints with no step by a person.
- With a delegation of a few minutes, a till prints across several renewals with
  no pause and no message.
- The Agent Host gets a new address while every till is closed. The tills print
  when they open.
- Odoo and the internet are off. The till prints until its delegation expires. It
  starts again by itself when Odoo returns.
- Revocation stops one till at once, and the other tills continue.
- A used invitation, an old one, a copied delegation, and a neutralized copy of the
  database all give no access.
- A lost reply and a reload during a print give no second receipt.

## 5. Drawer, scale, and scanner

**Works at the end:** The till opens its drawer, reads the scale, and receives
barcodes through the Rust Agent.

### Build in stage 5

1. The drawer pulse as Device Work with its own permission.
2. Scale and scanner readings as streams with a bounded buffer and visible gaps.
3. A lease for each Device that one till uses at a time.

### Prove in stage 5

- A lost reply never opens the drawer twice.
- An old or missing weight never looks like a new one.
- Two tills compete for one scale, and only the lease holder reads it.
- A slow page costs the Agent no memory and delays no other till.
- A Device that is unplugged and plugged in again comes back by itself.

## 6. Device Center

**Works at the end:** The desktop app shows the Agent, the Devices, the work, and
the connected applications. It can create an invitation. It runs on Rune.

### Build in stage 6

1. Admission of Device Center by its package identity
   ([ADR-0044](../adr/0044-register-local-administrator-keys-through-the-os.md)).
2. The app on the same SDK calls as the CLI. It holds no rule of its own.
3. Tray, startup, notifications, and the connection states of the
   [reference](README.md#pairing-experience-and-connection-states).

### Prove in stage 6

- A program with another package identity gets no access.
- A slow start of the Agent shows Starting and not a failure.
- The Agent and its accepted work continue when the app closes.
- A keyboard and a screen reader reach each action.
- Headless scenes gate each Rune update.

## 7. Replace the Python Agent

**Works at the end:** The shop runs on the Rust Agent. The repository has no
Python Agent, no Zenoh, no step-ca, and no local certificate.

### Build in stage 7

1. The signed MSIX with the Rust Agent, the CLI, and Device Center.
2. The cutover: drain the POS, install, invite Odoo, print. The new store imports
   nothing ([ADR-0045](../adr/0045-cut-over-to-the-rust-agent-with-a-fresh-store.md)).
3. The removal of the Python Agent, the Zenoh routers, step-ca, HTTPS enrollment,
   the GPUI app, and the old setup gates. The Controller leaves the installation.
4. The release notes, the installation guide, and an updated
   [architecture](../../ARCHITECTURE.md).

### Prove in stage 7

Run these against the packaged files and not a development build:

| Scenario | Required result |
| --- | --- |
| Clean installation with no other service | A receipt prints, with the steps of stage 4 and no others |
| All scenarios of stages 1 to 6 | Pass on the installed package |
| Upgrade and restart of the Agent Host | Grants stay, and the tills reconnect by themselves |
| Lost key file or damaged database | The Agent starts empty, says so, and a new invitation repairs it |
| Uninstall | No service, key, or receipt data stays |
| Diagnostics export | No secret and no receipt content |
| One day in the shop | No lost and no double receipt. Memory stays inside its budget |

Practice the cutover and the way back to the old package before the shop closes
for it. The owner of the shop approves the cutover.

## Hand over between tasks

Record the stage, the commit, the versions, the results, and the next step in the
design record of the stage. Link the code and the evidence. A stage is complete
only when each required scenario has a result.
