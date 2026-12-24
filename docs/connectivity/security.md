# Security model

**Status:** Target design. It replaces the security rules of the Python Agent.
**Updated:** 2026-12-23.

Read this before you add a key, a token, a signature, a sandbox, or an approval
step. Each of those must stop a threat in the first table. If it does not, leave
it out.

## Who we defend against

| Threat | Defense |
| --- | --- |
| Another machine on the network | iroh authenticates every peer. A key with no grant reaches nothing |
| Another program or user on the Agent Host | The operating system guards the registration pipe and the files of the Agent |
| A web page from another origin | It holds no grant. The embedded relay admits only the origins of connected applications |
| A paired Client that misbehaves | Its grant names its Devices and permissions. Its queue is bounded |
| A recorded session, decrypted later | Every session uses X25519MLKEM768 |
| A lost reply, a crash, or a power cut | Durable acceptance and Idempotency Keys. Doubt becomes Outcome Unknown |

We do not defend against these:

- **An administrator of the Agent Host.** This person can replace the Agent.
- **A stolen disk without BitLocker.** Disk encryption belongs to the operating system.
- **A compromised Odoo server.** It can use the Devices in its own grant and nothing else.
- **A POS browser that lies to Odoo about a print.** Odoo already trusts the same
  browser for the sale and the payment.

## The seven rules

1. **A key is an identity.** The transport proves it. Names and origins are labels.
2. **The Agent decides.** One Authority checks each operation against a grant in
   its own store.
3. **An administrator approves once.** Creating an invitation is the approval.
4. **A token exists only where the Agent cannot look something up.** Odoo signs
   for its browsers, because the Odoo server cannot reach the Agent.
5. **Complex input stays outside the Agent.** The SDK turns an image into dots
   before it sends them.
6. **Safe Rust is the sandbox.** A process boundary needs a reason that the type
   system does not cover.
7. **Nothing that expires waits for a person.** Software renews it early and in
   silence, or it does not expire.

## Connect Odoo

```mermaid
sequenceDiagram
    actor Admin as Administrator
    participant Agent
    participant Page as Odoo settings page
    participant Odoo as Odoo server
    participant POS as POS browser
    Admin->>Agent: inari invite odoo
    Agent-->>Admin: Invitation, valid 10 minutes, one use
    Admin->>Page: Paste it
    Page->>Odoo: Ask for the public key of this database
    Page->>Agent: Redeem the invitation with that key
    Note over Agent: Stores one grant for Odoo
    Agent-->>Page: Agent identity, addresses, Devices
    Page->>Odoo: Save the Agent and the chosen printer
    Note over POS,Odoo: Later, on every POS load
    POS->>Odoo: Ask for access with the browser key
    Odoo-->>POS: Signed delegation, valid 7 days
    POS->>Agent: Connect, prove the browser key, print
```

The cashier sees nothing. A new till needs no step at the Agent.

Stripe Terminal has the same shape: register the reader once with a code, then
the backend gives each POS a short-lived token
([Stripe](https://docs.stripe.com/terminal/payments/connect-reader)).

### Grants

A grant has a holder key, Devices, permissions, and one flag that lets the holder
delegate. It does not expire. It is a row in the store, so a revocation works at
once.

Only a delegating holder signs tokens. A delegation is an
[`rcan`](https://github.com/n0-computer/rcan/blob/02cb2a226d3a40a46988f67a296adbd992b55aa8/src/lib.rs)
token: issuer, audience, owner, capability, expiry, and an Ed25519 signature. The
Agent accepts it when all of these are true:

- The issuer holds an active grant that lets it delegate.
- The owner is this Agent.
- The audience is the browser key that signed this TLS session.
- The token has not expired, and its audience is not revoked.

The browser gets the overlap of the token and the grant of Odoo. A delegate
cannot delegate again.

### Browser key

The browser keeps a non-exportable WebCrypto Ed25519 key. After it connects, it
signs a value that both ends derive from the TLS session
([`export_keying_material`](https://docs.rs/iroh/1.7.0/iroh/endpoint/struct.Connection.html#method.export_keying_material)).
A copied token or signature is useless on another connection.

### The Odoo key

Odoo 19 ships a `certificate.key` model that creates Ed25519 keys and signs with
them ([source](https://github.com/odoo/odoo/blob/a12376c3d0880c183ab7e50ed8f4ae2a745d7f17/addons/certificate/models/key.py#L468)).
Inari uses it, so Odoo needs no OpenBao, OIDC, or Controller.

A staging copy of the database would copy this key and could then print in the
shop. The addon therefore ships a `neutralize.sql` that deletes it, which is how
Odoo disables payment providers in a copy
([example](https://github.com/odoo/odoo/blob/a12376c3d0880c183ab7e50ed8f4ae2a745d7f17/addons/payment/data/neutralize.sql)).

## Nothing to renew by hand

A person acts once, when the invitation connects Odoo. After that:

| What can go stale | How it stays fresh |
| --- | --- |
| Delegation of a till, 7 days | The SDK asks Odoo for a new one on each page load and once a day. It sends the new one over the open connection, so printing never pauses |
| Addresses of the Agent | The Agent signs its new addresses and sends them to Odoo when the network changes. Tills read them there and keep the last ones for offline use |
| Session keys | iroh makes new ones for each connection |
| Grant of Odoo, Agent key, Odoo key | They do not expire. Revoke a grant to end it |
| Certificates | None exist |

A till therefore works for at least six days without Odoo. In the last two days
the POS shows one line that says when printing stops and that Odoo must be
reachable. When Odoo returns, the SDK renews the delegation by itself, also after
it expired. Nobody pairs the till again.

The addresses use [pkarr](https://pkarr.org), which iroh already speaks. The
record is at most 1104 bytes, has the signature and the time of the Agent, and
can hold every relay address of the Agent. iroh has the
[publisher](https://docs.rs/iroh/1.7.0/iroh/address_lookup/struct.PkarrPublisher.html)
for the Agent and the
[resolver](https://docs.rs/iroh/1.7.0/iroh/address_lookup/struct.PkarrResolver.html)
for the browser. The addon supplies the two HTTP routes between them. It stores a
record only for a connected Agent, with a valid signature and a newer time than
the saved one. No public lookup service takes part.

Without this step, a router that gives the Agent Host a new address overnight
would stop every till in the morning.

One case needs a person: an Agent that lost its key or its store needs a new
invitation. That is the cost of having no backup.

## Print without a driver

Windows loads `usbprint.sys` for every USB printer, with no vendor driver
([Microsoft](https://github.com/MicrosoftDocs/windows-driver-docs/blob/c779498a4d68206f49527dabb499ebb5b8e429f2/windows-driver-docs-pr/print/printer-connected-to-a-usb-port.md)).
The Agent opens that device and writes ESC/POS to it. Network printers use TCP.

| | Windows print queue | Direct USB |
| --- | --- | --- |
| Setup | Vendor driver and a queue | Plug it in |
| A stuck write | Needs a process that we can kill | Overlapped I/O with a deadline |
| Paper or cover problem | What the driver reports | Status byte of the printer |
| Evidence | `spooler` | `transport`, or `device` when the printer confirms |
| Receipt on disk in plain text | Yes, in the spool folder | No |

Microsoft plans to end third-party printer drivers. Since January 2026 a new
driver reaches Windows Update only case by case, and from July 2027 existing ones
get security fixes only ([plan](https://github.com/MicrosoftDocs/windows-driver-docs/blob/c779498a4d68206f49527dabb499ebb5b8e429f2/windows-driver-docs-pr/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows.md)).
Installed drivers keep working, so this supports the choice but does not force it.

Two Rust projects print this way
([escpos-rs](https://github.com/fabienbellanger/escpos-rs/blob/46a82c3d54c9852b5717d3a2662096f69667391a/src/io/driver.rs#L690),
[labellab](https://github.com/itsh-neumeier/labellab/blob/2b9068f7823bbc89c82104b9b51e8e0aff857a2d/crates/ll-transport/src/usbprint.rs)).
escpos-rs warns that ESC/POS status replies often do not arrive on this path, so
the design relies on the status byte of `usbprint.sys` only.

### Prove this first

No source answers these questions. A test on the Agent Host with the real printer must:

1. LocalService can open the device.
2. The device opens while a print queue for the same printer exists.
3. A cancelled write ends when the printer is off or has no paper.
4. The status byte shows missing paper.

If 1 or 3 fails, the Driver uses the print queue from a separate process, because
Windows gives no safe way to stop a stuck queue call.

## Why there is no sandbox

Chromium follows the
[Rule of 2](https://chromium.googlesource.com/chromium/src/+/0e13ab57c48b9581a6d0e8426110478c153b05c4/docs/security/rule-of-2.md):
of untrustworthy input, an unsafe language, and high privilege, pick at most two.
The Agent is safe Rust, except for small, reviewed Windows calls. It also drops
the complex input. The SDK sends a raster: a width, and one bit for each dot.

Odoo already does this conversion in the browser for Epson printers
([source](https://github.com/odoo/odoo/blob/a12376c3d0880c183ab7e50ed8f4ae2a745d7f17/addons/point_of_sale/static/src/app/utils/printer/epson_printer.js#L107)).
The SDK owns the same step for native and browser Clients, so the same image
always gives the same dots.

## What the Agent stores

| Data | Where | Protection |
| --- | --- | --- |
| Agent key | Its own file | DPAPI for the service account, and an access list with only the service and SYSTEM |
| Grants, revocations, work | SQLite | Access list of the folder |
| Raster of accepted work | A BLOB in the row of the work | Deleted in the transaction that ends the work, with `secure_delete` |
| Invitations | Memory | One use, 10 minutes, gone on restart |

- **One transaction accepts work.** The raster and the row commit together, so no
  orphan file, reservation, or manifest can exist. One raster is at most 1 MiB and
  one Device holds at most 64 items.
- **DPAPI, not a TPM.** Tailscale sealed its state with the TPM by default and
  reversed that in 1.92.5. Its engineer calls the feature "too support intensive",
  because TPMs fail for harmless reasons such as a firmware update
  ([statement](https://news.ycombinator.com/item?id=46532492),
  [docs](https://tailscale.com/docs/features/secure-node-state-storage)).
  WireGuard for Windows uses DPAPI and an access list
  ([design](https://github.com/WireGuard/wireguard-windows/blob/6ece77bc487c8aa697e3c092197621c4f3e5ccb8/docs/attacksurface.md)).
- **No backup.** The store holds a few grants and recent work, so recovery is a new
  invitation. If the key file or the database is missing or damaged, the Agent sets
  the old files aside, reports it, and starts with a new key and an empty store. A
  temporary read error stops the start instead. An old copy on another computer
  therefore gives no access. The POS shows its unfinished prints as Outcome Unknown.
- **No encryption of receipts inside the database.** The key would sit beside the
  data under the same account. The POS browser also keeps its orders in IndexedDB
  without encryption.

An administrator can still put back older files on the same host, which restores
the grants in them. That person already controls the Agent, so nothing here tries
to detect it.

## What this feels like

```console
> inari devices
POS-80   receipt printer   usb   ready   576 dots

> inari test-print POS-80
Sent to the printer, which reports no error.

> inari invite odoo --device POS-80 --allow print,drawer
Paste this into Odoo › Settings › Inari. It works once, for 10 minutes.
inari7f3k…

> inari clients
odoo.example.com   POS-80   print, drawer   3 tills today
```

```rust
let agent = sdk::connect(&invitation).await?;
let work = agent.device("POS-80").print(&receipt, key).await?;
match work.outcome().await? {
    Outcome::Printed(evidence) => done(evidence),
    Outcome::Failed(reason) => explain(reason),
    Outcome::Unknown => ask_the_operator(),
}
```

A retry with the same `key` never prints twice. The caller handles no token,
certificate, port, or reconnect.

## What goes away

| Old rule | Why it existed | Now |
| --- | --- | --- |
| Authority bundle, signed with four OpenBao keys | The Controller owned Device access | A grant row |
| Signed Driver Profiles and a Hardware Certification Matrix | Remote approval of hardware | Profiles are constants in the signed Agent. A test print shows that a printer works |
| Access tokens, DPoP, nonces, replay cache | HTTP has no peer identity | The browser signs the TLS session |
| Pairing Request, Pairing Window, three-word phrase | A person approved each browser | One invitation for each Odoo database |
| Controller sync every 24 hours | Bounded trust while offline | The 7-day delegation |
| Worker sandbox and Resource Broker | Python and PDF parsers handled the input | Rule of 2 |
| Encrypted spool, key rotation, TPM anchor | Receipts and rollback | One transaction, short retention, and BitLocker, which setup must check |
| Signed print evidence and scale readings | The browser carries them to Odoo | Typed messages over the session |
| Signed Release Set | Versions had to match | The Contract Major in the protocol name, and digests pinned in Git |
| Decommission Runs and purge authority | Removal across a fleet | Revoke the grant, then uninstall |

These stay: durable acceptance, idempotency, Outcome Unknown, content-free logs,
the signed MSIX, signed addon images with provenance, dependency cooldown,
post-quantum key exchange, and the elevated CLI.

## Rejected alternatives

| Alternative | Reason |
| --- | --- |
| Biscuit, macaroons, or Cedar | The Agent checks its own grants and knows a handful of permissions. Fly.io's survey of token formats ends with "boring, trustworthy random tokens are underrated" ([survey](https://fly.io/blog/api-tokens-a-tedious-survey/)) |
| A token for every grant | The Agent has a database, and a row is easier to revoke |
| JWT for the delegation | It adds a header, an algorithm choice, and JSON rules. `rcan` has one format and one algorithm |
| `nusb` for USB printers | It needs the WinUSB driver in place of `usbprint.sys`, so the user must change a driver |
| AppContainer or a restricted token for Drivers | It protects against code that we do not ship |

## Risks we accept

- **A leaked invitation connects a stranger.** It works once, for 10 minutes, and
  the real user then sees an error. `inari clients` shows the holder, and
  revocation is one command.
- **A stolen Odoo POS session can print and open the drawer** from inside the
  network until its delegation expires. Revoking one browser key or the grant of
  Odoo stops it at once.
- **`rcan` is young.** It is version 0.4, about 800 lines, and has no audit. One
  module contains it. Odoo writes the same format in Python, and shared fixtures
  check both sides.
- **The browser ML-KEM group has no audit.** An iroh maintainer says n0 is looking
  into it ([issue](https://github.com/n0-computer/iroh/issues/4744)). The X25519
  half keeps today's protection.
