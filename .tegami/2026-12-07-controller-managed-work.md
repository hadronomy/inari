---
packages:
  "group:controller-chart": patch
---

### Remove Managed Work, Controller jobs, and Agent commands

The Controller no longer accepts Managed Work, signs Dispatch Envelopes,
protects payloads with OpenBao Transit, or sends commands to Agents. The
`/managed-work` and `/jobs` API routes are gone, and so is the `operator` role.
A database migration drops the Managed Work, payload, command, and Agent State
tables.

Enrollment now takes only the transport identity key. An Agent that sends
`dispatch_key` or `state_signing_jwk` is rejected, so upgrade the Agent at the
same time as the Controller.

Remove these Helm values before you upgrade: `managedGateway.controllerActions`,
`managedGateway.dispatch`, `managedGateway.payloadProtection`, and the
`operator` entry in `identity.oidc.roleMapping`. The chart no longer mounts a
dispatch key or an OpenBao token. The default `server.maxBodySizeBytes` is now
1 MiB.
