---
status: superseded
superseded_by: ["0052"]
---

# Approve POS browser pairings in a Pairing Window

A Device Manager opens a Pairing Window for one Agent. While the window is
open, the Agent approves each Pairing Request that meets the rules below. Nobody
confirms each browser.

The Device Manager opens the window in one of two places:

- In Device Center on the Agent Host, with operating-system authentication.
  This works with no WAN.
- In Odoo, after an Odoo identity check. Odoo sends the command to the
  Controller, and the Controller sends it to the Agent over the managed plane.

A window has one Agent, the Odoo origins of that Agent's Device Bindings, and a
duration. The default is 15 minutes and the maximum is 60 minutes. The Device
Manager can close the window early. When a window opens, the Agent also checks
the Pairing Requests that are still pending.

The Agent approves a Pairing Request only when all of these are true:

- The Pairing Assertion verifies with the Odoo key that the Controller
  registered for the Device Binding.
- The assertion names this Agent, the browser key thumbprint, and a Binding
  Scope of this Agent.
- The relay recorded the same exact origin for the session key.
- The request did not arrive as 0-RTT data.
- The window is open.

Outside a window, a Pairing Request stays pending until its ten-minute expiry.
Device Center and Odoo show it with an action that opens a window.

Device Center and Odoo list each new Client Pairing with its time and its
origin. A Device Manager can revoke it. The Controller audit log records each
window and each approval.

The three-word phrase goes. It let a person compare two screens for each
browser. The Pairing Assertion binds the browser key, and the pinned
`EndpointId` authenticates the Agent, so the phrase adds no check that a person
still does.

The trade-off: while a window is open, any browser with a valid Odoo POS session
for a bound origin, and a network path to the Agent, can pair. The window is
short, the Device Manager opens it on purpose, and each pairing is visible and
revocable.

This amends the per-browser approval step in
[ADR-0009](0009-pair-each-pos-browser-with-a-client-key.md) and
[ADR-0047](0047-reach-the-agent-from-pos-browsers-through-an-embedded-relay.md).
The Pairing Assertion, the browser key, the exact origin, the ten-minute
request expiry, and the outage rules of ADR-0009 stay.

The rejected alternatives were approval for each browser in Device Center,
which makes a person go to the Agent Host, often another machine than the POS
lane; remote approval for each browser, which keeps one human step for every
kiosk profile; and approval on any valid assertion with no window, which lets a
stolen Odoo session pair at any time.
