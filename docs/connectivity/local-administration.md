# Local administration

**Status:** Stage 1 design record.

This record covers the first slice from the [baseline](baseline.md#first-slice):
`inari status` reads the readiness and the events of the Rust Agent.
[ADR-0044](../adr/0044-register-local-administrator-keys-through-the-os.md) and
[ADR-0051](../adr/0051-admit-the-cli-by-elevation-for-one-connection.md) hold
the security decisions.

## What the caller writes

```rust
let agent = sdk::admin::connect(&Channel::Installed).await?;
println!("{}", agent.readiness().await?.version);

let mut events = agent.subscribe().await?;
while let Some(event) = events.next().await {
    match event? {
        Event::Readiness(readiness) => show(readiness),
        Event::AdministratorConnected { principal } => log(principal),
        Event::Disconnected => show_reconnecting(),
        Event::Gap { .. } => {} // The next event is a fresh readiness.
    }
}
```

The caller does not register a key, dial an address, or reconnect. A
subscription starts with the current readiness. It sends it again after each
gap, so the caller never has to read it separately.

## Modules

| Crate | Interface | Hides |
| --- | --- | --- |
| `contract` | ALPN, `AdminRequest`, reply and event types, close codes, `loopback_endpoint` | Post-quantum provider, QUIC limits, timeouts |
| `key-registration` | `Channel`, `register`, `Listener::serve` | Pipe and socket names, DACL, owner check, impersonation, framing |
| `sdk` | `admin::connect`, `Agent`, `Events`, `AdminError` | Transport key, registration, connection reuse, backoff |
| `inari` | `inari status`, `inari serve`, `inari service` | Admission, event fan-out, Windows service lifecycle |

`key-registration` holds both ends of the channel. The pipe owner, the DACL,
and the owner check are one invariant, so they change in one place.

## One connection

```mermaid
sequenceDiagram
    participant CLI as inari status
    participant OS as Pipe or socket
    participant Agent as Agent service
    CLI->>OS: Open
    OS-->>CLI: Access denied, unless an Agent Administrator
    CLI->>OS: Read the owner, stop unless it is the Agent
    CLI->>Agent: Register this key
    Agent-->>CLI: Agent endpoint ID and loopback port
    CLI->>Agent: iroh connection, inari/admin/1
    Note over Agent: Admits the key once
    CLI->>Agent: Readiness, Subscribe
```

## Failures

| `AdminError` | Cause | Retried by `Events` |
| --- | --- | --- |
| `Unavailable` | No Agent, a lost connection, or a missed deadline | Yes |
| `Busy` | The Agent holds its maximum of connections or registrations | Yes |
| `AccessDenied` | The OS refused the caller | No |
| `UntrustedAgent` | The channel belongs to another account | No |
| `NotRegistered` | The Agent did not know the key | Yes, with a new registration |
| `Incompatible` | The Agent has another Contract Major | No |

`readiness` retries once on a new connection, because it changes nothing. Each
request has a deadline of 5 s, which is longer than the silence limit below.

## Limits

| Limit | Value | At the limit |
| --- | --- | --- |
| Key Registration message | 4 KiB | The Agent closes the channel |
| Key Registration exchange | 2 s, 8 at a time | The exchange fails, or the client waits |
| Registered keys that have not connected | 16, for 10 s | `Busy` |
| Administrative connections | 16 | `Busy` |
| Requests open on one connection | 8 | The client waits for a stream |
| Events waiting for one subscriber | 256 | `Gap` with the count, then a fresh readiness |
| Silence on a connection | 4 s, with a keep-alive every second | The connection ends |

One ring of 256 events serves every subscriber, so a slow subscriber costs no
memory. irpc fixes its own message limit at 16 MiB. A registered administrator
could therefore make the Agent buffer up to 8 × 16 MiB on one connection. The
QUIC connection window of 256 KiB holds the bytes that arrive ahead of a reader.

## Changes to earlier picks

| Pick | Change | Evidence |
| --- | --- | --- |
| CLI key in the OS secret store | In memory, one key per run | [ADR-0051](../adr/0051-admit-the-cli-by-elevation-for-one-connection.md) |
| `interprocess` at both ends | `interprocess` for the listener, the standard library for the client | `interprocess` 2.4.11 opens a client pipe without `SECURITY_SQOS_PRESENT`, so the server could impersonate an elevated caller |
| `after_handshake` hook | The check is the first line of the protocol handler | The endpoint has one ALPN, so the hook would repeat the check |
| `Authorized<T>` on each request | Arrives with Client Grants in stage 2 | Every administrative request needs the same right |
| `EventFilter::All` | Removed | Nothing needs a second value |

## Acceptance

`deploy/windows/tests/verify-local-administration.ps1` runs scenarios 1 to 5 on a
Windows runner, with the real service account and a second, standard account.
The test suite of each crate covers the rest.
