# Gateway protocol

This document is the wire contract between an Inari edge agent and a managed
controller. It describes the protocol implemented by the Rust controller and
Python agent in this repository.

The agent always connects outward:

- HTTPS handles invitation preview and enrollment;
- Zenoh carries status, events, errors, and liveliness after enrollment.

The Controller sends nothing to the Agent over Zenoh. It observes the Agent.

The local HTTP API used by Odoo and Device Center is a separate boundary and is
not part of this protocol.

The key words **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** are
used as defined by [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and
[RFC 8174](https://www.rfc-editor.org/rfc/rfc8174).

## Version and compatibility

The current draft version is `2026-10-03`.

An enrollment request contains the agent’s preferred version and the versions
it supports. The controller MUST return one of those versions as
`selected_protocol_version`. If there is no overlap, enrollment fails and the
agent MUST NOT open the managed data plane.

Applied protocol changes update the Rust types, Python models, shared fixtures,
tests, and this document together.

## Identity and trust

Each agent keeps a persistent logical and cryptographic identity:

- `agent_id` — stable managed agent identifier;
- `key_id` — identifier for the signing key;
- `public_jwk` — Ed25519 public key in OKP JWK form;
- `csr_pem` — PKCS#10 request signed by that key;

During enrollment the controller MUST:

1. accept only the supported Ed25519 JWK shape;
2. calculate and validate the RFC 7638 thumbprint;
3. verify the CSR signature;
4. compare the CSR subject public key with the JWK;
5. bind the enrollment credential, protocol version, invitation state, and
   agent identity in one transaction;
6. consume a one-use credential only when enrollment succeeds.

An issued certificate MUST bind to the enrolled `agent_id`. Its SANs and key
usage MUST stay within the authorization approved by the controller.

Protocol `2026-10-03` authenticates enrollment with the invitation and signed CSR.
An installed certificate is not part of the enrollment request. A fresh invitation
can replace an obsolete certificate without changing the protected Agent Identity.
Upgrade the Agent and Controller together before enabling managed enrollment.
The Controller migration removes the unused stored Agent certificate column.

The Agent MUST compare the cached CA with the pinned SHA-256 fingerprint before
accepting an installed certificate or sending a certificate request. A different
cached CA triggers root bootstrap. The Agent MUST validate the installed client
chain, identity, usage, and validity against that root. An invalid certificate
requires fresh enrollment. When a fresh one-time token exists, the Agent replaces
the certificate and retains its private key. All CA endpoints MUST use HTTPS
without URL credentials, query, or fragment.

## Invitation bootstrap

An authenticated operator creates invitations through the controller UI. The
secret-bearing setup link has this form:

```text
https://controller.example.com/setup/{invitation_id}#code=INR-...
```

URL fragments are not sent to the web server. The server renders a neutral
setup page; hydrated Rust reads and validates the fragment, then offers the
equivalent `inari://enroll?...#code=...` handoff to Device Center.

The public preview endpoint is intentionally secret-free:

```http
GET /api/inari/v1/invitations/{invitation_id}
Accept: application/json
```

It may return the controller and organization identity, invitation state,
expiry, supported protocol versions, and certificate posture. It MUST NOT
return the invitation code, a digest of that code, or any credential material.

Invitation creation, listing, and revocation are private server functions under
the controller’s OIDC session and role policy. They do not add administrative
routes to the public API.

## Enrollment

### Request

```http
POST /api/inari/v1/enrollments
Authorization: Bearer <one-use-invitation-code>
Content-Type: application/json
```

```json
{
  "protocol": {
    "version": "2026-10-03",
    "supported_versions": ["2026-10-03"]
  },
  "agent_id": "agt_123",
  "key_id": "kid_123",
  "public_jwk": {
    "kty": "OKP",
    "crv": "Ed25519",
    "alg": "EdDSA",
    "use": "sig",
    "kid": "kid_123",
    "x": "..."
  },
  "csr_pem": "-----BEGIN CERTIFICATE REQUEST-----\n...\n-----END CERTIFICATE REQUEST-----\n",
  "snapshot": {
    "generated_at": "2026-07-15T10:00:00Z",
    "protocol": {},
    "service": {},
    "security": {},
    "runtime": {"inventory": {"devices": []}},
    "capabilities": {},
    "observability": {}
  }
}
```

`agent_id`, `key_id`, `public_jwk`, `csr_pem`, and `snapshot` are required.
Unknown fields are rejected. The snapshot describes the Agent’s observed state
and capabilities. It never grants permissions to the Controller.

The Controller retains each registered transport identity key with its owner,
public-key thumbprint, and first registration time. Enrollment cannot assign a
registered key to another Agent; that request returns `409`.

Migration `m20261207_223037_remove_managed_work` deletes the dispatch and Agent
State keys and permits only the `transport_identity` purpose. Upgrade the Agent
and Controller together. An Agent that still sends `dispatch_key` or
`state_signing_jwk` fails enrollment.

All API errors use [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457) problem
details with `Content-Type: application/problem+json`.

### Device inventory

Every enrollment and managed snapshot MUST contain `runtime.inventory.devices`.
The list contains only the Devices that the operator confirmed for this Controller.
An empty list withdraws every Device from this Agent's Controller Projection.
Local Device Work and local discovery remain independent of that selection.

Each Device item uses this closed contract. Unknown or missing fields invalidate
the complete inventory.

```json
{
  "device_id": "dev_counter",
  "kind": "printer",
  "device_class": "physical",
  "display_name": "Front counter",
  "system_name": "POS-80",
  "driver_key": "windows.spooler",
  "connection_state": "online",
  "transport": "spooler",
  "identity_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "capabilities": ["raw", "text"],
  "metadata": {}
}
```

- `kind` is `printer`, `scale`, `scanner`, or `display`.
- `device_class` is `physical` or `virtual`.
- `connection_state` is `online` or `offline`.
- `transport` is `spooler`, `network`, `usb`, `hid`, or `serial`.
- `identity_digest` is the lowercase SHA-256 digest of the UTF-8 Agent identity
  stable key. The Agent MUST NOT publish that raw stable key.
- `capabilities` contains distinct discovery values: `raw`, `text`, `documents`,
  or `cash_drawer`. These values do not authorize Device Work.
- `metadata` contains at most 16 KiB of serialized JSON.

The list contains at most 1,024 Devices. Names contain 1–1,024 UTF-8 bytes and
no control characters. Device identifiers and `(kind, identity_digest)` pairs
MUST be unique within one Agent inventory. While a Device remains in the
Projection, its identifier MUST retain its kind and identity digest.

The Controller keys Device rows by `(agent_id, device_id)`. Separate Agents can
publish the same host-local Device identity. A valid snapshot replaces only
its Agent's Projection and retains each present Device's `first_seen_at`.
Withdrawal removes the Device row. Re-addition starts a new `first_seen_at`
and can use a new identity digest. It does not restore Device Binding or
Device Capability authority.
The Controller currently stores an empty Device Capability list. Discovery does
not prove a Driver Profile, Device Test Result, or Hardware Certification Matrix entry.

The Controller applies a snapshot only to its current enrollment and only when
`generated_at` exceeds the latest applied snapshot. Exact publication replay
and older snapshots preserve history without changing the Projection.
Equal timestamps also preserve the applied snapshot. The latest status query
returns only a publication whose snapshot matches the current Projection.
New enrollment resets the Projection to its new Site. Credential retirement
deletes that Agent's Projection. Historical publications remain available.

Invalid inventory rejects the whole publication or enrollment transaction.
The Controller records rejected publications as `agent.inventory_rejected`
audit events with outcome `denied`. These records contain no inventory content.

#### Inventory rollout

Upgrade every Agent before deploying this Controller change. Older Agents omit
the required inventory fields, so the new Controller rejects their enrollment
and snapshot publications. The protocol draft remains `2026-10-03`.
Changes to this closed Device item contract require an explicit protocol upgrade.

Stop old Controller replicas before applying migration
`m20261005_223036_project_device_inventory`. The Helm migration hook runs before
the Deployment update. The `Recreate` strategy alone does not stop old replicas
before that hook. Keep the old replicas at zero until the migration completes.
Old replicas cannot read the renamed Device column or the
new composite key. A rollback across this schema migration requires a matching
Recovery Point and its Release Set.

The migration clears derived Device rows with unverified identity fingerprints.
Current Agent snapshots rebuild them. It preserves invitations, publications,
and Print Audit Records.

### Response

```json
{
  "selected_protocol_version": "2026-10-03",
  "controller": {
    "name": "Acme Inari Controller",
    "instance_id": "controller-01"
  },
  "data_plane": {
    "kind": "zenoh",
    "session_mode": "client",
    "connect_endpoints": ["tls/router.example.com:7447"],
    "namespace": "iot/v1/agents/agt_123",
    "serialization": "json",
    "auth": { "kind": "mtls" },
    "tls": { "close_link_on_expiration": true }
  },
  "certificate": {
    "mode": "step_ca",
    "enrollment": {
      "base_url": "https://ca.example.com",
      "trust": {
        "root_fingerprint": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
      },
      "bootstrap_auth": {
        "type": "ott",
        "token": "short-lived-agent-bound-token",
        "expires_at": "2026-07-15T10:05:00Z"
      },
      "subject": "agt_123",
      "authorized_sans": ["urn:inari:agt_123"],
      "requires_mutual_tls_after_issuance": true
    }
  },
  "enrolled_at": "2026-07-15T10:00:02Z"
}
```

The response rules are:

- `selected_protocol_version` is required and must have been advertised;
- `data_plane.kind` is `zenoh` and `session_mode` is `client`;
- `connect_endpoints` and `namespace` identify the managed data plane;
- `certificate` is optional, but a `step_ca` value contains one cohesive
  enrollment object;
- `bootstrap_auth.token` is a short-lived secret. The agent stores it only in
  protected secret storage and removes it after use or expiry.

### Invitation consumption and retry

The Controller consumes an invitation in the database transaction that stores
the Agent. The transaction locks the invitation row and reads the current time
after it gets the lock. An invitation that expires while a request waits for
the lock rejects that request. The transaction then does these steps in
sequence:

1. It rejects the request when the failed-attempt limit is reached.
2. It compares the invitation secret. A wrong secret records a failed attempt,
   commits that record, and returns `403`.
3. It rejects an expired invitation and an invitation for a different
   Organization or Site.
4. It mints the one-time CA token. It does not use the network while it holds
   the lock.
5. It stores the Agent, its verification keys, the invitation state, the
   snapshot, the enrollment fingerprint, and one `agent.enrolled` audit event.
   Then it commits.

If token creation or a write fails, the transaction rolls back. The invitation
stays `created`, and the Agent can send the same request again.

The enrollment fingerprint is the SHA-256 digest of the
[RFC 8785](https://www.rfc-editor.org/rfc/rfc8785) form of the validated facts:
Agent ID, key ID, CSR fingerprint, transport key thumbprint, Organization,
Site, protocol version, and namespace.
The enrollment time and the snapshot are not part of the fingerprint.

When the Agent does not receive the response, it can send the same request
with the same invitation code. The Controller accepts this retry only when all
these conditions are true:

- the invitation is `enrolled` and has not expired;
- the request comes from the bound Agent and key;
- the enrollment fingerprint is the same;
- no later enrollment changed the Agent.

An accepted retry returns a new one-time token and the original `enrolled_at`.
It does not write the Agent, its keys, or the audit event again. The retry
holds a shared lock on the Agent until it commits. An enrollment through another
invitation that changes the Agent waits for that lock. A changed
request from the bound Agent returns `409`. A request from another Agent returns
`403`. An `online`, `revoked`, `expired`, or `failed` invitation returns `403`.
Revocation of an `enrolled` invitation stops all later retries.

Invitations have no `claimed` state. The migration changes a `claimed`
invitation to `failed`, so that Agent needs a new invitation. An `enrolled`
invitation from before the migration has no fingerprint. A retry with that
invitation returns `409`.

### step-ca exchange

For `step_ca` enrollment:

1. The Agent requires a valid SHA-256 `root_fingerprint` before any CA request.
   It fetches `GET /root/{root_fingerprint}` and reads the JSON `ca` PEM string.
   It verifies exactly one CA root against that fingerprint.
2. It submits the same CSR with the controller-minted one-time token to the
   step-ca `POST /sign` endpoint.
3. It verifies that the returned certificate contains the CSR key, the authorized
   identity, client authentication usage, and `digitalSignature` key usage.
   It verifies the full chain against the pinned root.
4. It stores the certificate and private key through the protected local
   credential boundary.
5. It opens Zenoh with mutual TLS.
6. Later renewals use certificate-backed authentication with `POST /renew`.

The CA response supplies untrusted intermediate certificates. It MUST NOT replace
the pinned root. The Agent stores the verified leaf and intermediate chain for
mutual TLS and preserves the root that passed fingerprint verification.
Root bootstrap rejects certificate bundles. Enrollment and renewal TLS trust
only the pinned root. They MUST NOT add operating-system trust roots or send a
one-time token before pinned trust is available.

Controller invitation preview and enrollment HTTPS use system trust and the
explicit Controller CA bundle. They MUST NOT use the managed CA or present a
managed client certificate. A new operator invitation supersedes cached enrollment
and configured enrollment credentials. Unsupported cached protocol versions
require fresh enrollment. Concurrent enrollment callers share one request, and a
superseded response MUST NOT consume a newer invitation.

Every data-plane operation requires a current certificate lifecycle result.
Validation failure closes an existing session before publication.
Certificate renewal opens a new session with the renewed certificate.

The controller mints the one-time CA token only after it has verified the
invitation and CSR. It MUST NOT persist or reuse that token.

The Agent Identity uses an Ed25519 key. Let `digest` be the lowercase hexadecimal
SHA-256 digest of the raw 32-byte public key. `agent_id` MUST equal `agt_` followed
by the first 24 digest characters. `key_id` MUST equal `kid_` followed by the first
12 digest characters. The Controller rejects different identifiers before it
reads the invitation or issues a CA token.

The CSR subject MUST contain exactly one common name equal to `agent_id`. Its
SAN extension MUST contain exactly one URI, `urn:inari:<agent_id>`. The Controller
checks the signed CSR and an existing certificate against this contract.
Certificate issuance and renewal use the same identity contract on the Agent.
The Agent rejects missing, additional, duplicate, or incorrectly typed names,
even when the CA signature and public key are valid.

Certificate names come from the protected Agent Identity. The Controller does
not accept a global SAN override. Remove `step_ca_authorized_sans` from a
Controller configuration and `managedGateway.certificate.stepCa.authorizedSans`
from Helm values when upgrading an existing step-ca deployment. A transport key
replacement creates a new Agent Identity.

## Zenoh keyspace

The controller assigns one namespace per agent. With
`iot/v1/agents/agt_123`, the protocol uses:

| Purpose | Key expression |
| --- | --- |
| Agent presence | `iot/v1/agents/agt_123/presence/agent` |
| Latest status | `iot/v1/agents/agt_123/status/latest` |
| Runtime event | `iot/v1/agents/agt_123/events/{message_id}` |
| Agent error | `iot/v1/agents/agt_123/errors/{message_id}` |

The agent holds a liveliness token at `{namespace}/presence/agent`. Presence is
an observation, not a delivery guarantee or replay mechanism. The router admits
only these Agent publications and the liveliness token. It drops every other
key.

The optional HTTP compatibility route exposes the same keyspace directly:

```http
GET /api/zenoh/v1/iot/v1/agents/agt_123/status/latest
```

It does not replace native Zenoh traffic. The typed Inari API exposes controller
resources such as `GET /api/inari/v1/agents/{agent_id}` separately; an agent
detail includes the latest durable status observed by the controller.

## Inventory read

The Odoo backend reads Inventory over a separate HTTPS workload API:

```http
GET /api/inari/v1/workload/inventory
Authorization: Bearer <oidc-workload-access-token>
```

The route accepts an OIDC workload access token. The token must use the
configured workload audience. It must contain `inari_database`,
`inari_company_id`, `inari_organization_id`, and an `inari_permissions` array
with `inventory:read`. The request must match the database, company, and
Organization in the token.

The identity issuer assigns `inari_permissions` to an approved workload
identity. OAuth request scopes select the audience and provider behavior. They
cannot grant Inari permissions. Missing, empty, or malformed permission arrays
are rejected. The array contains at most 16 ASCII permission names, each with
at most 64 bytes and no whitespace or control characters.

The response contains `scope`, `organization_name`, `observed_at`, `sites`,
`agents`, and `devices`. The scope comes from the authenticated identity. It
has no request parameters. One read-only PostgreSQL snapshot supplies all
records and its observation time. Each collection has a 2,000-record limit.
Overflow rejects the whole response. Device identities are unique within their
Agent. Inventory does not authorize Device Work or claim Hardware
Certification. Odoo pulls; the Controller never calls Odoo.

## Agent publications

The agent publishes a discriminated message for each outcome:

- `agent.status.snapshot` — current service, security, runtime, capability, and
  inventory state;
- `agent.runtime.event` — local job or device event;
- `agent.error` — managed transport or execution failure.

Each publication has a stable `message_id`. The Agent persists publications
in its outbox before sending them. A publication becomes sent after Zenoh
accepts the publish. There is no end-to-end storage receipt. The Controller
stores publications idempotently by `message_id`.

### Operator selection

For a managed connection, the Agent MUST publish only the Device IDs that the
operator confirmed in native Setup for the current Controller. This selection
controls inventory, its Device counts, Device events, and local job events.
A missing or invalid confirmation publishes no Devices. A new invitation clears
the selection. The Agent reads selection changes without a runtime restart.
It checks pending Device and local job events again before publication. Events
for unselected Devices leave the outbox without a delivery record.

Selection does not grant a Device Capability, replace Device Test evidence, or
change Local Device Work.

## Payload size

Publications contain no document bytes. Runtime events and errors carry
identifiers, states, and safe details only.

## Controller compatibility

A compatible controller:

- implements the preview and enrollment routes;
- authenticates and transactionally consumes one-use credentials;
- selects an advertised protocol version;
- verifies JWK, CSR, and certificate identity binding;
- returns Zenoh endpoints, namespace, and step-ca bootstrap material;
- consumes typed agent publications from the assigned namespace;
- sends no commands to the agent;
- protects the data plane with TLS and agent client certificates;
- keeps `/api` responses JSON or Zenoh-compatible and outside the Leptos
  fallback.

Deployment topology and certificate ownership are described in
[Managed deployment](managed_gateway_stacks.md). The HTTP view of the keyspace
is documented in [Zenoh HTTP compatibility](zenoh_rest_axum.md).
