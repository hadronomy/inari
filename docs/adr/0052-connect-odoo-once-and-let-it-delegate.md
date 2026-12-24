---
status: accepted
---

# Connect Odoo once and let it delegate

An administrator connects an application to the Agent with one invitation. The
invitation holds the Agent identity, its addresses, and a random secret. It works
once, for 10 minutes. Creating it is the approval, so nobody confirms anything
else.

The Agent then stores one Client Grant for the key of the application. The grant
names the Devices and the permissions. The grant of Odoo also lets it delegate.
Odoo signs a 7-day `rcan` delegation for the key of each POS browser. The SDK
renews it on each page load and once a day, over the open connection. The Agent checks the signature, the grant, and the
proof of the browser key. A new till therefore needs no step at the Agent.

The Odoo database owns its signing key through the `certificate.key` model of
Odoo 19. A neutralized copy of the database loses the key.

The Odoo settings page is a Client too. It reads the Devices from the Agent and
saves the chosen one in Odoo. The invitation carries the relay addresses. When
they change, the Agent publishes them to Odoo as a signed pkarr record, and the
browsers read them there. No person renews a permission or corrects an address.
The Controller therefore has no part
in Device setup, pairing, or access. It stays out of the product until a customer
has several Sites to manage.

This supersedes ADR-0003, ADR-0004, ADR-0009, ADR-0014, and ADR-0049. It amends
ADR-0015, because Odoo reads Devices from the Agent; ADR-0046, because the
Controller is parked; and ADR-0047, which loses the Pairing Assertion and the
addresses from the Controller. The browser key and its proof over the TLS session
stay.

The cost: whoever holds a leaked invitation can use it first. A stolen Odoo POS
session on the network can use the Devices of that grant until its delegation
expires or somebody revokes it.

The rejected alternatives were a Pairing Window, which makes a person act for
each new till; a second approval after the invitation, which asks the same person
the same question twice; and a grant row for each browser, which needs the Odoo
server to reach the Agent.
