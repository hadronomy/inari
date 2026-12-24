---
status: accepted
---

# Trust the session instead of signing each message

Agent messages carry no signature of their own. The iroh session proves who sent
them. This covers print evidence, scale readings, lease events, and Device state.

The signatures existed because the browser carries this data to Odoo. Odoo
already trusts that browser for the sale, the payment, and the weight on the
receipt line, so a signature on the print result adds no real check.

The Agent therefore needs one key, and Odoo needs one key. No system issues
certificates or publishes key sets for them.

Versions match through the Contract Major in the protocol name. The MSIX
signature protects the Agent, and the deployment repository pins each image by
digest, as ADR-0021 requires. Removal is one action: revoke the grant, then uninstall the addon.

This supersedes ADR-0025, ADR-0029, ADR-0042, and ADR-0043. It amends ADR-0010
and ADR-0011, which lose their signed envelopes and readings; ADR-0017, where a
Device change needs a test print but no signed revision; and ADR-0048, which loses the authority bundle and its
ML-DSA signature.

The cost: Odoo cannot prove later that the Agent itself reported a result. If a
law asks for that proof, the Agent can sign one export for that purpose.
