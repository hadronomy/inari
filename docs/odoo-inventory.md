# Odoo Inventory client

Each Odoo company uses one Organization Workload Identity. Configure its
`client_id`, exact OIDC `issuer_url`, and Organization in Odoo. The company
setup record supplies the Controller HTTPS origin. Neither record stores a
credential or access token.

## Provision the credential

Store the client credential in OpenBao KV v2 at:

```text
<mount>/inari/odoo/<sha256-of-exact-database-name>/companies/<company-id>/workload
```

The mount defaults to `secret`. `INARI_OPENBAO_CREDENTIAL_MOUNT` selects another
mount. The database digest uses the UTF-8 database name, including its exact case.
Use this JSON shape for the KV secret data:

```json
{
  "database": "production",
  "company_id": "7",
  "organization_id": "org_example",
  "client_id": "odoo-company-7",
  "issuer_url": "https://identity.example.com",
  "client_secret": "<client-secret>",
  "scopes": ["openid", "urn:zitadel:iam:org:project:id:<controller-project-id>:aud"]
}
```

Include any scope that the OIDC provider requires for the Controller audience.
The access token must carry that audience and these exact claims:
`inari_database`, `inari_company_id`, `inari_organization_id`, and
`inari_permissions`. The issuer assigns permissions to the approved service
identity. OAuth request scopes cannot grant Inari permissions. The Controller
checks them before it returns Inventory. The client rejects KV data whose
identity fields differ from the selected Odoo company identity.

Assign only `inventory:read`. In ZITADEL, select JWT
access tokens for the service account. A Complement Token action must match the
exact service user, Organization owner, and client identity before it assigns
the Inari claims. Do not derive permissions from requested scopes or editable
user metadata.

## Connect and synchronize inventory

In the Odoo Devices list, select **Connect Controller**. Enter the company,
Controller HTTPS origin, Organization identity, identity issuer, and workload
client identity. The wizard obtains the protected credential from OpenBao and
checks the exact company inventory before it creates the connection.

**Synchronize** refreshes the same company. A scheduled task runs every five
minutes. A complete response updates Organizations, Sites, Agents, and Devices,
then archives absent records. Invalid responses and failed requests preserve
the previous inventory. An older snapshot cannot replace a newer snapshot.

The Devices list shows connection state separately from Device Health.
Discovery does not create a certified capability or activate a Device Binding.
A signed Driver Profile and a passed Device Test remain required for receipts.

The Odoo pod uses `INARI_OPENBAO_ADDR` and `INARI_OPENBAO_KUBERNETES_ROLE` to
exchange its projected ServiceAccount token for a short-lived OpenBao token.
The same OpenBao connection settings serve Pairing Assertions and Inventory.
Grant this workload role read access only to its required company credential
paths, plus the Pairing Assertion Transit operations it needs.

OpenBao CA and client-certificate settings retain the `INARI_OPENBAO_*` names.
`INARI_OIDC_CACERT` and `INARI_CONTROLLER_CACERT` optionally select PEM CA bundles
for the other HTTPS connections. TLS certificate verification is required.

## Authentication and Retry

The client uses OIDC discovery and `client_credentials` with
`client_secret_basic`. Discovery must return the configured issuer and a token
endpoint on the same HTTPS origin. Each credential component uses form encoding
before HTTP Basic authentication.

Access tokens must expire within 15 minutes. The client caches them in memory
and refreshes before expiry. Refresh reads the current OpenBao credential, so
credential rotation needs no Odoo database change. An HTTP `401` permits one
reauthentication attempt. Redirects are disabled on all credential-bearing
requests, and response bodies have explicit size and time limits.

The Controller never calls Odoo. Odoo pulls Inventory on its own schedule.

## Verification

Run the isolated transport and identity tests from the repository root:

```sh
uv run --all-packages --group odoo-tests pytest \
  packages/odoo-inari/tests/test_controller_client.py \
  packages/odoo-inari/tests/test_inventory.py
```

Run the model and access-rule tests against a disposable Odoo 19 database with
the addon installed:

```sh
odoo --addons-path=addons,packages/odoo-inari -d inari_test \
  -u inari_devices --test-enable --test-tags /inari_devices --stop-after-init
```
