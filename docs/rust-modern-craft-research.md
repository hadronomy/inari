# Modern Rust for Inari (late 2026)

> Supporting research for the Rust rewrite. It does not change a repository file.
> It adds to [Rust developer experience](rust-dx-research.md) (tools, lints,
> CI, nextest, insta, crate table) and
> [Rust architecture analogs](rust-architecture-analogs-research.md)
> (sans-IO cores, actors, simulation). This file does not repeat their findings.
> It cites them as **DX §n** and **Analogs §n**.

Checked 2026-12-07. The toolchain pin is Rust 1.100.1, edition 2024, resolver 3.
Release facts come from `RELEASES.md` in rust-lang/rust at commit
[`2510ca87`](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md)
(2026-12-04). In this file, **R#L** is a link to a line of that file.
Crate data comes from the crates.io API on 2026-12-07.
Project code links use the revisions in [Source revisions](#source-revisions).

## Summary

1. Write `async fn` in traits. Declare the trait method as
   `fn f(&self) -> impl Future<Output = T> + Send` when a multi-thread runtime
   calls it. iroh 1.6 does this. Return type notation is still unstable.
2. Edition 2024 already gives let chains, `use<..>` capture rules, unsafe
   `extern` blocks, unsafe attributes, and shorter tail-expression temporaries.
   Use them. Do not write workarounds for the old rules.
3. Rust 1.89 to 1.100 add tools that remove crates and helper code:
   `File::lock` (1.89), `cfg_select!` (1.95), `if let` guards (1.95),
   `assert_matches!` (1.96), `bool::ok_or` (1.98), the `!` type (1.100), and
   `core::mem::DropGuard` (1.100).
4. Errors: `thiserror` 2 enums in libraries and the SDK; `n0-error` at the
   iroh boundary (DX §9); `anyhow` only in the binary's `main` and xtask.
5. Concurrency: one `CancellationToken` tree and one `TaskTracker` per process;
   `JoinSet` for request-scoped fan-out; bounded `mpsc` per actor;
   `spawn_blocking` only for bounded work, a dedicated thread for the SQLite actor.
6. Tests with the most value per hour: proptest state-machine tests on the
   sans-IO cores, insta snapshots of effect logs, and a seeded simulation.
   Add AFL++ through `cargo afl` on the wire decoder. Run `cargo-mutants` on
   the cores on a schedule. Use loom only for a custom lock-free protocol.
7. Do not use unstable features. Section 1.6 lists them.

---

## 1. Language and standard library, Rust 1.75 to 1.100

Each entry gives the version, what it replaces, and an Inari example.
"Edition 2024" means the feature needs the 2024 edition, which Inari uses.

### 1.1 Async

**`async fn` and return-position `impl Trait` in traits — 1.75**
([R#L3412](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L3412),
[blog](https://blog.rust-lang.org/2023/12/21/async-fn-rpit-in-traits/)).
Replaces `#[async_trait]` and its boxed futures for static dispatch.

The caller cannot add a `Send` bound to the future later. The compiler warns
(`async_fn_in_trait`) when a public trait uses bare `async fn`. The blog
recommends one of two shapes: write `-> impl Future<Output = T> + Send` in the
trait, or generate two traits with `trait_variant::make`. Implementations can
still write `async fn`.

iroh 1.6 uses the first shape. `ProtocolHandler` declares
`-> impl Future<Output = Result<(), AcceptError>> + Send`, and the doc tells
implementers to write `async fn accept` ([iroh protocol.rs L228-L276](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/protocol.rs#L228-L276)).
For dynamic dispatch, iroh writes a second trait, `DynProtocolHandler`, that
returns `Pin<Box<dyn Future + Send + '_>>`, with a blanket impl. It does not
use `async-trait` or `trait-variant`
([L329-L336](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/protocol.rs#L329-L336)).

```rust
/// A Driver talks to one Device. The Agent runs it on the multi-thread runtime.
pub trait Driver: Send + Sync + 'static {
    /// Implementations can write `async fn submit(...)`.
    fn submit(&self, job: &DeviceWork)
        -> impl Future<Output = Result<OutputEvidence, DriverError>> + Send;
}
```

Rules for Inari:

- Internal traits: `async fn` is fine when every caller is generic and no task
  spawn needs `Send`. In practice, the Agent spawns, so write `+ Send`.
- SDK traits that a wasm32 caller implements: do not require `Send`. A browser
  future is `!Send`. Use `#[trait_variant::make(Driver: Send)]` only if one
  trait must serve both. `trait-variant` 0.1.3 (2026-07-22, rust-lang org).
- `dyn` trait objects: write the boxed-future companion trait by hand, as iroh
  does. Use `dynosaur` 0.3.1 (2026-07-03) only if several traits need it.
  `async-trait` 0.1.92 (2026-08-08) still works, but it boxes every call and
  hides the future type.

**Return type notation (`T::method(..): Send`) — unstable.** Tracking issue
[#109417](https://github.com/rust-lang/rust/issues/109417) is open with label
`S-tracking-impl-incomplete`. **Async fn in `dyn` traits — unstable**
([#133119](https://github.com/rust-lang/rust/issues/133119)). Do not use either.

**Async closures and `AsyncFn*` — 1.85**
([R#L1988](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1988),
[blog](https://blog.rust-lang.org/2025/02/20/Rust-1.85.0/)).
Replaces `F: Fn() -> Fut, Fut: Future` pairs. The closure can borrow from its
captures across an `.await`. `AsyncFn`, `AsyncFnMut`, and `AsyncFnOnce` are in
the prelude.

```rust
async fn with_retry<T>(
    policy: &RetryPolicy,
    mut op: impl AsyncFnMut() -> Result<T, TransportError>,
) -> Result<T, TransportError> { /* ... */ }

with_retry(&policy, async || session.resubscribe(&cursor).await).await?;
```

Limit: you cannot name a `Send` bound on the future of an `AsyncFn` bound on
stable Rust. Use the async closure for local helpers. Use a plain trait with
`impl Future + Send` when the work goes into `tokio::spawn`.

**`std::task::Waker::noop` — 1.85**
([R#L2033](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2033)).
Replaces `futures::task::noop_waker`. Use it in a test that polls a future once
to prove that it is pending.

### 1.2 Control flow and patterns

**Let chains — 1.88, edition 2024**
([R#L1574](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1574),
[edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/let-chains.html)).
Replaces nested `if let` and `matches!` plus `unwrap`.

```rust
if let Some(lease) = self.leases.get(&job_id)
    && lease.attempt == reply.attempt
    && let Ok(evidence) = OutputEvidence::try_from(reply.body)
{
    effects.push(Effect::Persist(JobRecord::completed(job_id, evidence)));
}
```

**`if let` guards in `match` — 1.95**
([R#L620](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L620),
[blog](https://blog.rust-lang.org/2026/04/16/Rust-1.95.0/)).
Replaces a guard plus a second `match` in the arm. The compiler does not use
the guard pattern for exhaustiveness. Inari's `wildcard_enum_match_arm` lint
still forces each enum variant to appear.

```rust
match event {
    Event::Reply { attempt, body } if let Some(job) = self.current(attempt) => job.finish(body),
    Event::Reply { .. } => Effects::ignore_stale(),
    Event::Tick(now) => self.on_tick(now),
}
```

**Exclusive range patterns `a..b` — 1.80**
([R#L2783](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2783)).
Replaces `a..=b-1`. Use for status-code and byte classes in Drivers.

**Inline `const { }` — 1.79**
([R#L2940](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2940)).
Use for compile-time assertions:
`const { assert!(MAX_FRAME <= u32::MAX as usize) };`.

**`assert_matches!` and `debug_assert_matches!` — 1.96**
([R#L552](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L552),
[blog](https://blog.rust-lang.org/2026/05/28/Rust-1.96.0/)).
Replaces `assert!(matches!(..))`, which prints no value on failure. Use it in
sans-IO tests: `assert_matches!(effects[0], Effect::Send(Frame::Ack { .. }));`.

**The never type `!` — 1.100**
([R#L18](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L18),
[blog](https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/)).
`!` is now a type you can write anywhere. `Infallible` is an alias of `!`.
`let Ok(v) = res;` is irrefutable when `res: Result<T, !>`. Since 1.92,
`unused_must_use` does not warn on `Result<(), !>`
([R#L1015](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1015)).

```rust
/// Runs until the transport fails. It never returns `Ok`.
async fn serve(self) -> Result<!, ServeError> { /* loop { ... } */ }
```

### 1.3 Types, traits, and lifetimes

**Precise capturing `use<..>` — 1.82; in traits — 1.87**
([R#L2485](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2485),
[R#L1689](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1689)).
In edition 2024, a return-position `impl Trait` captures every lifetime in
scope ([edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/rpit-lifetime-capture.html)).
This replaces the `Captures<'a>` trick and `+ 'a` bounds. Use `use<>` to say
that the returned value does not borrow `self`:

```rust
impl Registry {
    /// The stream owns its data. The caller can drop the registry lock.
    pub fn device_ids(&self) -> impl Iterator<Item = DeviceId> + use<> {
        self.devices.keys().copied().collect::<Vec<_>>().into_iter()
    }
}
```

**Trait upcasting — 1.86**
([R#L1852](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1852),
[blog](https://blog.rust-lang.org/2025/04/03/Rust-1.86.0/)).
Replaces an `as_any(&self) -> &dyn Any` method on each trait.
`trait DynDriver: Any + Send + Sync` lets a test coerce `&dyn DynDriver` to
`&dyn Any` and downcast to the fake Driver.

**`core::error::Error` — 1.81**
([R#L2706](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2706)).
`Error` is now in `core`. thiserror 2 uses it in `no_std` builds. For Inari this
matters little: `wasm32-unknown-unknown` has `std`. `Error::provide` is still
unstable ([#99301](https://github.com/rust-lang/rust/issues/99301)).

**`#[diagnostic::on_unimplemented]` — 1.78; `#[diagnostic::do_not_recommend]` — 1.85**
([R#L3068](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L3068),
[R#L1990](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1990)).
Use them on an SDK trait that callers implement or pass, so the compiler error
names the fix. 1.90 split the lint for bad diagnostic attributes into four
lints ([R#L1311](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1311)).

```rust
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a Device Center event handler",
    note = "implement `sdk::EventHandler`, or pass a closure `|event| ...`"
)]
pub trait EventHandler { /* ... */ }
```

**Explicitly inferred const arguments (`_`) — 1.89**
([R#L1437](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1437)).
`let header: [u8; _] = *b"INARI\0\0\1";`. **`mismatched_lifetime_syntaxes`**
warns when an argument and the return value name the same lifetime in
different ways (`&self` and `Foo<'_>` against `Foo`) ([R#L1438](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1438)).

### 1.4 Lints and attributes

**`#[expect(lint, reason = "...")]` — 1.81**
([R#L2658](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2658),
[blog](https://blog.rust-lang.org/2024/09/05/Rust-1.81.0/)).
Replaces `#[allow]`. The compiler warns (`unfulfilled_lint_expectations`) when
the lint no longer fires, so the exception cannot outlive its cause. Inari
already enforces this with `clippy::allow_attributes` (`Cargo.toml`). Since
1.100, `#[expect(dead_code)]` inside an already-dead parent does not fire a
false warning ([R#L22](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L22)).

**`dead_code_pub_in_binary` — 1.97, allow by default**
([R#L428](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L428)).
It reports unused `pub` items in a binary crate. Turn it on in the `inari`
binary crate and the Device Center binary, where `pub` has no outside caller.

**Unsafe attributes and unsafe `extern` blocks — 1.82, required in edition 2024**
([R#L2487](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2487),
[R#L2492](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2492),
[edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-attributes.html)).
Write `#[unsafe(no_mangle)]`, `#[unsafe(export_name = "...")]`, and
`unsafe extern "system" { safe fn GetCurrentProcessId() -> u32; }`. Mark each
foreign function `safe` or `unsafe` in the block. Clippy's
`undocumented_unsafe_blocks` applies to the block's `// SAFETY:` comment.

**`unsafe_op_in_unsafe_fn` — warn by default in edition 2024**
([edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-op-in-unsafe-fn.html)).
Inari's `[workspace.lints.rust] unsafe_op_in_unsafe_fn = "warn"` repeats the
edition default. It does no harm. Remove it, or raise it to `deny`.

**`std::env::set_var` and `remove_var` are `unsafe` in edition 2024**
([edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/newly-unsafe-functions.html)).
Inari's `clippy.toml` already bans them. Keep the ban: it also blocks the call
inside an `unsafe` block.

### 1.5 Standard library APIs that replace crates or helpers

| API | Version | Replaces | Inari use |
| --- | --- | --- | --- |
| `LazyLock`, `LazyCell` ([R#L2830](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2830)) | 1.80 | `once_cell::sync::Lazy`, `lazy_static!` | A compiled `regress` pattern. Avoid global mutable state. |
| `LazyLock::get`, `force_mut` ([R#L807](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L807)) | 1.94 | `OnceLock` plus a closure | Read a value without forcing it |
| `OnceLock` (1.70), `OnceLock::wait` ([R#L1916](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1916)) | 1.86 | `once_cell::sync::OnceCell` | Agent Boot Identity, set once at start |
| `File::lock`, `try_lock`, `lock_shared`, `unlock` ([R#L1496](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1496)) | 1.89 | `fs2`, `fs4`, `fd-lock` | One Agent per data directory: `try_lock` on `agent.lock` before opening SQLite. Unsupported on Solaris since 1.98. |
| `cfg_select!` ([R#L686](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L686)) | 1.95 | `cfg-if` | Windows service vs Unix daemon entry; rustfmt formats modules in it since 1.98 |
| `Result::inspect_err`, `Option::inspect` ([R#L3355](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L3355)) | 1.76 | `map_err` that returns the same error | `.inspect_err(\|e\| tracing::warn!(error = %e, "lease renew failed"))?` |
| `Option::is_none_or` ([R#L2524](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2524)) | 1.82 | `map_or(true, ..)` | `deadline.is_none_or(\|d\| now < d)` |
| `Option::take_if` ([R#L2833](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L2833)) | 1.80 | `if` plus `take()` | Drop a pending pairing code after expiry |
| `Vec`, `HashMap`, `BTreeMap::extract_if` ([R#L1726](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1726), [R#L1625](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1625), [R#L1200](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1200)) | 1.87, 1.88, 1.91 | `retain` plus a second pass | Remove expired leases and return them as effects in one pass |
| `get_disjoint_mut` ([R#L1907](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1907)) | 1.86 | `split_at_mut`, index tricks | Move a job between two queues of one `HashMap` |
| `VecDeque::pop_front_if` ([R#L956](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L956)) | 1.93 | `front()` then `pop_front()` | Drain timed-out entries from a FIFO |
| `fmt::from_fn` ([R#L961](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L961)) | 1.93 | A one-use wrapper type with `Display` | A redacted view of a Client Grant in a log field |
| `Duration::from_mins`, `from_hours` ([R#L1179](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1179)) | 1.91 | `from_secs(60 * n)` | Default lease and pairing timeouts |
| `PanicHookInfo::payload_as_str` ([R#L1173](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1173)) | 1.91 | Two `downcast_ref` calls | The service panic hook that logs through `tracing` |
| `bool::ok_or`, `ok_or_else` ([R#L373](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L373)) | 1.98 | `if !x { return Err(..) }` | `grant.allows(op).ok_or(AuthzError::Denied { op })?` |
| `Option`, `Result::map_or_default` ([R#L375](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L375)) | 1.98 | `map_or(Default::default(), ..)` | |
| `str::strip_circumfix` ([R#L368](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L368)) | 1.98 | Two `strip_*` calls | Parse `"<...>"` and quoted tokens in Driver replies |
| `str::trim_prefix`, `trim_suffix`, `Path::trim_prefix` ([R#L103](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L103)) | 1.100 | `strip_prefix(..).unwrap_or(s)` | Remove an optional `inari://` scheme |
| `core::mem::DropGuard` ([R#L98](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L98)) | 1.100 | `scopeguard` | Roll back an in-memory admission count on every exit path; call `DropGuard::dismiss` on success |
| `Vec::from_fn` ([R#L108](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L108)) | 1.100 | `(0..n).map(..).collect()` | |
| `Vec::push_mut`, `insert_mut` ([R#L694](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L694)) | 1.95 | `push` then `last_mut().unwrap()` | Removes an `unwrap` that the lints reject |
| `Atomic*::update`, `try_update` ([R#L680](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L680)) | 1.95 | `fetch_update` with its odd argument order | A sequence counter |
| `RwLockWriteGuard::downgrade` ([R#L1042](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1042)) | 1.92 | Drop then re-lock | |
| `std::io::pipe` ([R#L1740](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1740)) | 1.87 | `os_pipe` | Driver worker stdio in a test harness |
| `std::fs::set_times` ([R#L243](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L243)) | 1.99 | `filetime` | |
| `String::from_utf8_lossy_owned` ([R#L240](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L240)) | 1.99 | `from_utf8_lossy(..).into_owned()` with a copy | Device text replies |
| `CommandExt::show_window` on Windows ([R#L109](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L109)) | 1.100 | `creation_flags(CREATE_NO_WINDOW)` | Start the driver worker with no console window |

Also note, for code review: `{integer}::strict_*` (1.91,
[R#L1157](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1157))
panics on overflow. Inari bans production panics, so use `checked_*` and a typed
error. The allocator API (`Allocator`, `Vec::new_in`) became stable in 1.100
([R#L53](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L53)).
Inari has no measured need for it.

### 1.6 Edition 2024 changes that affect daily code

Source: [Rust 2024 edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
([SUMMARY.md at `ab8544ae`](https://github.com/rust-lang/edition-guide/blob/ab8544aeed7b792984366aa122ac19bd47ad9a2f/src/SUMMARY.md)).
The edition became stable in 1.85 ([R#L1986](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L1986)).

| Change | Effect on Inari code |
| --- | --- |
| [RPIT lifetime capture](https://doc.rust-lang.org/edition-guide/rust-2024/rpit-lifetime-capture.html) | `-> impl Trait` captures all in-scope lifetimes. Add `+ use<..>` to narrow. Delete `Captures` helpers. |
| [`if let` temporary scope](https://doc.rust-lang.org/edition-guide/rust-2024/temporary-if-let-scope.html) | A temporary in `if let x = lock.lock()...` drops before `else`. This removes a class of self-deadlock. |
| [Tail expression temporary scope](https://doc.rust-lang.org/edition-guide/rust-2024/temporary-tail-expr-scope.html) | Temporaries in a block's tail drop before locals. `cell.borrow().len()` as a tail no longer outlives `cell`. |
| [Match ergonomics reservations](https://doc.rust-lang.org/edition-guide/rust-2024/match-ergonomics.html) | No `mut`, `ref`, or `&` on a binding under a default binding mode. Write the pattern explicitly. |
| [Unsafe `extern`](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-extern.html), [unsafe attributes](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-attributes.html) | See 1.4. |
| [`static mut` references](https://doc.rust-lang.org/edition-guide/rust-2024/static-mut-references.html) | Deny by default. Use `OnceLock`, atomics, or `&raw`. |
| [Never type fallback](https://doc.rust-lang.org/edition-guide/rust-2024/never-type-fallback.html) | Fallback is `!`. Since 1.100, this applies on all editions. |
| [`gen` keyword](https://doc.rust-lang.org/edition-guide/rust-2024/gen-keyword.html) | `gen` is reserved. Do not name a field or function `gen`; use `generation`. `gen` blocks stay unstable ([#117078](https://github.com/rust-lang/rust/issues/117078)). |
| [Prelude](https://doc.rust-lang.org/edition-guide/rust-2024/prelude.html) | `Future` and `IntoFuture` are in the prelude. Delete `use std::future::Future;`. |
| [Cargo resolver 3](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-resolver.html) | Picks dependency versions that fit `rust-version`. Inari sets `resolver = "3"`. |
| [Override inherited `default-features`](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-inherited-default-features.html) | Since 1.99, a member can turn off a workspace dependency's default features ([R#L252](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L252)). |
| [Rustdoc combined doctests](https://doc.rust-lang.org/edition-guide/rust-2024/rustdoc-doctests.html) | Doctests compile as one binary. A doctest that needs its own process sets `standalone_crate`. |

### 1.7 Unstable: do not use

The pinned toolchain is stable. These features need nightly. Do not write
code, macros, or `cfg` gates that expect them.

| Feature | Tracking issue | Stable alternative |
| --- | --- | --- |
| Return type notation (`T::f(..): Send`) | [#109417](https://github.com/rust-lang/rust/issues/109417) | `-> impl Future + Send` in the trait |
| Async fn in `dyn Trait` | [#133119](https://github.com/rust-lang/rust/issues/133119) | A boxed-future companion trait (iroh) |
| `gen` blocks and functions | [#117078](https://github.com/rust-lang/rust/issues/117078) | An `Iterator` struct, or `std::iter::from_fn` |
| `try` blocks | [#154391](https://github.com/rust-lang/rust/issues/154391) | A closure or a helper function that returns `Result` |
| `Error::provide` (generic member access) | [#99301](https://github.com/rust-lang/rust/issues/99301) | Fields on the error type |
| Async drop | [#126482](https://github.com/rust-lang/rust/issues/126482) | An explicit `async fn shutdown(self)` |
| `impl Trait` in type aliases and associated types | [#63063](https://github.com/rust-lang/rust/issues/63063) | A named future struct or a boxed future |
| Trait aliases | [#41517](https://github.com/rust-lang/rust/issues/41517) | A trait with a blanket impl |
| `derive(CoercePointee)` | [#123430](https://github.com/rust-lang/rust/issues/123430) | `Arc<dyn Trait>` |

Status read from the GitHub issues API on 2026-12-07: all open.

---

## 2. Error design

DX §9 already sets `n0-error` near iroh and `thiserror` 2 elsewhere. This
section adds the evidence from more projects and the split between the SDK and
the Agent binary.

### 2.1 Crates

| Crate | Latest | Released | Signal |
| --- | --- | --- | --- |
| `thiserror` | 2.0.21 | 2026-09-23 | dtolnay; 617 M recent downloads |
| `anyhow` | 1.0.105 | 2026-11-23 | dtolnay; 337 M recent downloads |
| `n0-error` | 1.0.3 | 2026-11-09 | n0; used by iroh 1.6 |
| `snafu` | 0.9.2 | 2026-07-21 | Active; 30 M recent downloads |
| `error-stack` | 0.8.0 | 2026-07-03 | HASH; 2 M recent downloads |
| `exn` | 0.3.1 | 2026-05-08 | Pre-1.0; 95 k recent downloads |
| `eyre` | 0.6.14 | 2026-08-11 | Active |
| `color-eyre` | 0.6.5 | 2025-05-30 | No release for 18 months |
| `miette` | 7.6.0 | 2025-04-27 | No release for 19 months |

### 2.2 What the reference projects do

| Project | Library errors | Binary errors | Source |
| --- | --- | --- | --- |
| uv | `thiserror` 2 enums per crate | `anyhow::Result` in `uv::run` | [Cargo.toml L120, L322](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/Cargo.toml#L120-L322), [lib.rs L14](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/crates/uv/src/lib.rs#L14) |
| ruff | `thiserror` 2 | `anyhow` | [Cargo.toml L74, L236](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/Cargo.toml#L74-L236) |
| jj | `thiserror` 2 in `jj-lib` | `CommandError { kind, error, hints }` with user hints | [command_error.rs L96-L121](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/cli/src/command_error.rs#L96-L121) |
| iroh 1.6 | `n0-error` `#[stack_error]` enums, `#[non_exhaustive]` | `n0_error::AnyError` | [endpoint.rs L885-L891](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L885-L891) |
| rust-analyzer | Hand-written types | `anyhow` | [Cargo.toml L103](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/Cargo.toml#L103) |
| tokio | Hand-written; no error crate | n/a | [tokio Cargo.toml](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/Cargo.toml) |
| Firezone | `thiserror` only when a caller matches | `anyhow` (a local `anyhow-ext` fork) with `.context` | [CODING_GUIDELINES.md L100-L110](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L100-L110), [Cargo.toml L98](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/Cargo.toml#L98) |
| Mullvad | `thiserror` 2 | `ErrorExt::display_chain` for logs | [talpid-error L6-L25](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/talpid-error/src/lib.rs#L6-L25) |

No surveyed project uses `snafu`, `error-stack`, or `exn`. The evidence for
those three in this kind of program is thin. Do not adopt them.

Firezone's rules are the clearest written policy
([L100-L110](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L100-L110)):

- Attach context that names the operation and its target.
- Define a typed error only if a caller matches on it.
- Handle an error once: propagate it or log it, not both.
- Do not turn an error into `None` or drop the `Result`.
- Return an error instead of a panic.

### 2.3 Rules for Inari

**SDK (native and wasm32).** Public `thiserror` 2 enums. The caller decides
recovery from the variant, not from the text.

```rust
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SubmitError {
    #[error("the Agent rejected the Client Grant")]
    Unauthorized,
    /// The Agent may have accepted the work. Reconcile with `job_status`.
    #[error("outcome unknown for {key}")]
    OutcomeUnknown { key: IdempotencyKey },
    #[error("connection lost")]
    Disconnected(#[source] ConnectionError),
}
```

- Put recovery data in fields (`key` above). Do not ask callers to parse text.
- Wrap transport errors in an SDK type. Do not expose `irpc` or `iroh` error
  types in the public API. The craft standard requires this boundary.
- Mark public error enums `#[non_exhaustive]`. iroh does this on every public
  error enum. See 7.4.
- Do not use `anyhow` or `n0_error::AnyError` in a public SDK signature.
  The caller cannot match on them.

**Agent internals.** Use `thiserror` (or `n0-error` next to iroh, per DX §9)
for any error that a caller branches on: authorization denial, Outcome Unknown,
storage conflict. Map each to a wire error code at the RPC adapter.

**Agent binary (`main`, composition root, xtask).** Use `anyhow` with
`.context("open database at {path}")` for startup failures that only end the
process. Return `anyhow::Result<ExitCode>` from `main`. This matches uv, ruff,
rust-analyzer, and Firezone.

**Logging an error chain.** With `tracing`, record the error as a field once
at the point that handles it: `tracing::warn!(error = %err.display_chain(), ...)`
(Mullvad), or `error = &err as &dyn std::error::Error` so that the subscriber
can walk `source()`. Do not log and also return.

**CLI diagnostics.** `miette` has no release for 19 months (DX §9). jj builds
its own `CommandError` with hints. Inari's CLI needs hints more than source
spans. Copy jj's shape: one error type with a kind, a source, and a list of
hints. See 6.3.

---

## 3. Async and concurrency

Analogs §1-§3 settle the actor-per-resource model and the sans-IO split. The
craft standard requires an owner for each task and bounded queues. This
section gives the concrete Tokio tools.

Crates: `tokio` 1.54.1 (2026-10-21), `tokio-util` 0.7.20 (2026-10-09). Both are
in the workspace already.

### 3.1 Which task collection

| Tool | Use for | Do not use for | Source |
| --- | --- | --- | --- |
| `tokio::task::JoinSet` | A bounded, request-scoped fan-out whose results you read. Drop aborts every task. | Long-lived tasks that never return a value. Results build up until `join_next`. | [JoinSet](https://docs.rs/tokio/1.54.1/tokio/task/struct.JoinSet.html) |
| `tokio_util::task::TaskTracker` | Process-lifetime tasks: actors, accept loops, per-Client sessions. A task frees its memory when it exits. `close()` then `wait()` drains. | Abort on drop. It does not abort. | [TaskTracker](https://docs.rs/tokio-util/0.7.20/tokio_util/task/task_tracker/struct.TaskTracker.html) |
| `tokio_util::sync::CancellationToken` | The shutdown signal. `child_token()` per subsystem, `run_until_cancelled(fut)`, `drop_guard()` | Data transfer | [CancellationToken](https://docs.rs/tokio-util/0.7.20/tokio_util/sync/struct.CancellationToken.html) |

The TaskTracker docs state both differences from `JoinSet`: memory and abort
on drop.

### 3.2 Structured shutdown for the Agent

Follow the Tokio shutdown guide: detect the signal, tell every task, wait for
them ([tokio.rs/topics/shutdown](https://tokio.rs/tokio/topics/shutdown)).

```rust
pub struct Supervisor {
    cancel: CancellationToken,
    tasks: TaskTracker,
}

impl Supervisor {
    pub fn spawn<F>(&self, name: &'static str, fut: F)
    where
        F: Future<Output = Result<(), TaskError>> + Send + 'static,
    {
        let cancel = self.cancel.child_token();
        self.tasks.spawn(async move {
            match cancel.run_until_cancelled(fut).await {
                Some(Err(error)) => tracing::error!(task = name, %error, "task failed"),
                Some(Ok(())) | None => tracing::debug!(task = name, "task stopped"),
            }
        });
    }

    /// Stops new work, then waits up to `grace` for tasks to finish.
    pub async fn shutdown(self, grace: Duration) -> Result<(), ShutdownTimeout> {
        self.cancel.cancel();
        self.tasks.close();
        tokio::time::timeout(grace, self.tasks.wait()).await.map_err(|_| ShutdownTimeout)
    }
}
```

Order the shutdown by ownership:

1. Stop admission: the RPC accept loop stops first.
2. Let the Device Work engine reach a durable point. Physical output in
   progress becomes Outcome Unknown, not a silent drop (craft standard).
3. Close the storage actor last. It flushes and commits.

`run_until_cancelled` drops the inner future. Use it only where the future is
cancellation-safe at every `.await`. The storage actor does not use it: it
drains its channel until every sender is gone.

### 3.3 Actors without a framework

One task, one bounded `mpsc::Receiver<Command>`, one message enum, and a
`oneshot` for each reply (Analogs §2, Firezone guideline
[L186-L187](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L186-L187)).
The pattern in Alice Ryhl's article, written by a Tokio maintainer, needs no
crate ([Actors with Tokio](https://ryhl.io/blog/actors-with-tokio/)).
The actor stops when the last `Sender` drops. A handle type owns the `Sender`
and exposes `async fn` methods, so callers never see the message enum.

- **Back-pressure.** Use bounded channels only. Firezone: "Wait for readiness
  instead of queueing more work" ([L188](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L188)).
  Use `Sender::reserve()` to get a permit before you build an expensive
  message ([docs](https://docs.rs/tokio/1.54.1/tokio/sync/mpsc/struct.Sender.html#method.reserve)).
- **Batching.** The storage actor reads with `recv_many` and groups commands
  into one transaction (Analogs §2, iroh-blobs).
- **Reply loss.** If the caller drops its `oneshot::Receiver`, the actor still
  completes the command. That is correct for durable writes. Document it.

### 3.4 The SQLite actor and blocking work

`rusqlite` 0.43.0 (2026-11-15) is synchronous. Its `Connection` is `Send` but
not `Sync`. Two options exist:

| Option | Evidence | Verdict |
| --- | --- | --- |
| A dedicated `std::thread` that owns the `Connection` and reads a `tokio::sync::mpsc` with `blocking_recv` | Tokio: "Use dedicated threads for long-lived or persistent blocking workloads" ([spawn_blocking](https://docs.rs/tokio/1.54.1/tokio/task/fn.spawn_blocking.html)) | **Use this.** |
| `spawn_blocking` per command | Each call holds a blocking-pool thread. It "cannot be aborted" | Use for bounded one-off work only |
| `tokio-rusqlite` 0.10.0 (2026-11-20) | It wraps the same dedicated-thread pattern | Not needed. The hand-written actor is about 100 lines and owns the transaction policy. |

The dedicated thread also keeps the `Connection` off executor threads, so a
slow `fsync` never stalls Tokio. Driver calls that block (for example a vendor
SDK) follow the same rule: a dedicated worker with a bounded queue and a
documented shutdown policy (craft standard).

### 3.5 `Send` bound strategy

- The Agent uses the multi-thread runtime. Every spawned future must be
  `Send + 'static`. Write `-> impl Future<Output = T> + Send` in traits (1.1).
- Do not hold a `std::sync::MutexGuard` or a `RefCell` borrow across `.await`.
  Edition 2024's shorter temporary scopes (1.6) help. Clippy's
  `await_holding_lock` and `await_holding_refcell_ref` catch the rest; both are
  in `clippy::suspicious`, on by default.
- Use `std::sync::Mutex` for short critical sections with no `.await` inside.
  Use `tokio::sync::Mutex` only when the lock must cross an `.await`.
  Prefer an actor to either.
- The SDK on `wasm32-unknown-unknown` is single-threaded. Do not force `Send`
  on SDK futures that a browser drives. Keep the Send bound in the native
  transport, not in the shared core types.

### 3.6 Cancellation safety

The `tokio::select!` docs list which methods are cancellation-safe
([select! § Cancellation safety](https://docs.rs/tokio/1.54.1/tokio/macro.select.html#cancellation-safety)):

- Safe: `mpsc::Receiver::recv`, `broadcast::Receiver::recv`,
  `watch::Receiver::changed`, `AsyncReadExt::read`, `StreamExt::next`.
- Not safe, loses data: `read_exact`, `read_to_end`, `write_all`.
- Not safe, loses queue position: `Mutex::lock`, `Semaphore::acquire`,
  `Notify::notified`.

Rules:

- In a `select!` loop, poll only cancellation-safe futures. Keep partial frame
  state in a struct that outlives the loop (craft standard).
- Firezone bans `select!` and uses `futures::future::select` or a hand-written
  poll function ([L55-L57](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L55-L57)).
  For sans-IO shells, a `poll`-style event loop fits better than `select!`:
  the core decides the next timeout, and the shell waits on I/O or that timer.
- Do not use `tokio::time::timeout` around a write that has physical effects.
  Timing out the future does not stop the Device. Record Outcome Unknown.

---

## 4. Testing

DX §4 settles nextest (configuration, slow-test timeouts), insta (CI review
flow), and doctests. Analogs §5 settles simulation: Firezone's seeded
in-process simulation, iroh's patchbay, iroh-blobs' LazyFS. This section ranks
the remaining tools by value per hour for Inari's two hard targets: the sans-IO
cores (pairing, Session lifecycle, Device Work engine) and the SQLite actor.

### 4.1 Crates and tools

| Tool | Latest | Released | Stable toolchain | Signal |
| --- | --- | --- | --- | --- |
| `cargo-nextest` | 0.9.152 | 2026-11-13 | Yes | Very active |
| `insta` | 1.49.0 | 2026-10-03 | Yes | Active; uv, ruff, jj, Mullvad |
| `proptest` | 1.12.0 | 2026-10-10 | Yes | Active; tokio, Firezone, Mullvad, iroh |
| `proptest-state-machine` | 0.9.0 | 2026-10-10 | Yes | Same repository as proptest; sequential only |
| `arbitrary` | 1.5.0 | 2026-10-06 | Yes | rust-fuzz |
| `afl` (`cargo afl`) | 0.19.1 | 2026-12-04 | Yes | 0.19.2 is 2 days old; Linux and macOS only ([book](https://rust-fuzz.github.io/book/afl/setup.html)) |
| `cargo-fuzz` | 0.13.2 | 2026-06-09 | **No, nightly** ([book](https://rust-fuzz.github.io/book/cargo-fuzz/setup.html)) | rust-fuzz |
| `bolero` | 0.13.7 | 2026-10-03 | Yes for property mode | One harness for proptest-style and fuzz engines |
| `loom` | 0.7.3 | 2026-11-08 | Yes | tokio runs it on labelled PRs (DX §4) |
| `shuttle` | 0.9.10 | 2026-11-05 | Yes | 0.9.11 is 5 days old; AWS |
| `cargo-mutants` | 27.1.0 | 2026-06-02 | Yes | No surveyed project runs it in CI (DX §4) |
| `criterion` | 0.8.2 | 2026-02-04 | Yes | jj, Firezone, ruff |
| `divan` | 0.1.21 | 2025-04-10 | Yes | No release for 20 months; Firezone uses it, ruff uses the CodSpeed fork |

Evidence from manifests: tokio declares `proptest` and `loom`
([tokio Cargo.toml L159-L174](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/Cargo.toml#L159-L174)).
Firezone declares `afl`, `arbitrary`, `proptest`, `criterion`, and `divan`
([rust/Cargo.toml L97-L222](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/Cargo.toml#L97-L222)).

### 4.2 Ranking for Inari

1. **proptest state-machine tests on each sans-IO core.** Highest value per
   hour. The core is a pure `step(state, event, now) -> effects` function.
   A reference model (a plain `HashMap` of jobs and their states) and the real
   core receive the same generated transitions. Check invariants after each
   step: no job runs twice for one Idempotency Key; a lost reply becomes
   Outcome Unknown; an expired lease never completes. `proptest-state-machine`
   gives shrinking to a minimal failing sequence. It is sequential, which fits
   a sans-IO core exactly.
2. **insta snapshots of the effect log.** A test feeds a scripted event list and
   snapshots the `Vec<Effect>` as YAML or `Debug`. Reviews show behavior change
   as a diff (DX §4).
3. **A seeded simulation that drives several cores together** (Agent engine +
   SDK Session + fake Driver) with dropped and reordered messages and a virtual
   clock. Analogs §5 gives the Firezone design. Start it once two cores exist.
4. **SQLite actor: contract tests on a real file, plus a model test.** Run the
   actor on a temporary file database. Use a proptest state machine whose model
   is an in-memory map, and compare after every command. Add LazyFS crash
   tests later for durability (Analogs §5); they need Linux.
5. **Fuzz the wire decoder and admission parsing.** Write the harness against
   `arbitrary`. Run it with `cargo afl` on stable Linux or macOS, as Firezone
   does. Commit the corpus as a regression suite. Do not use `cargo-fuzz`: it
   needs nightly.
6. **`cargo-mutants` on the core crates, on a schedule.** It shows assertions
   that the property tests do not make. Run it weekly, not on every PR. It
   is slow on large crates ([mutants.rs](https://mutants.rs/)).
7. **Shell tests with a paused clock.** `#[tokio::test(start_paused = true)]`
   (feature `test-util`) makes timers deterministic in the Tokio shell
   ([tokio::test](https://docs.rs/tokio/1.54.1/tokio/attr.test.html)).

**Not now:**

- **loom or shuttle.** Both explore thread interleavings of custom
  synchronization. Inari's design uses actors and Tokio channels, which have
  their own loom tests in tokio. Use loom only if Inari writes a lock-free
  structure (craft standard).
- **bolero.** It unifies property and fuzz harnesses. No surveyed project uses
  it; evidence is thin. proptest for properties and `arbitrary` for the AFL
  harness cover the same ground with tools the analogs already use.
- **Benchmarks.** Add `criterion` 0.8 when a resource budget needs a number.
  Prefer it over `divan`, which has had no release for 20 months.

### 4.3 `assert_matches!` and test lint policy

Use `assert_matches!` (1.96) for enum results. `clippy.toml` already allows
`unwrap`, `expect`, `dbg!`, and print in tests. Test helpers outside
`#[cfg(test)]` (for example a `testing` feature module) do not get that
exemption. Return `Result` from those helpers.

---

## 5. Observability

DX §7 settles one init function, a reloadable `EnvFilter`, Firezone's level
rules, `tracing-appender` options, tokio-console, and panic hooks. This
section adds field and span practice, Windows service files, and metrics.

Crates: `tracing` 0.1.44 (2025-12-18), `tracing-subscriber` 0.3.23 (2026-03-13),
`tracing-appender` 0.2.5 (2026-04-17). All are in the workspace.

### 5.1 Spans and events

- **Spans carry context; events carry facts.** Firezone: "Prefer
  `tracing::Span`s to provide context to a log statement over including fields
  in individual events, especially in highly-concurrent code"
  ([AGENT.md L35](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/AGENT.md#L35)).
  In Inari, open one span per Client session (`client_id`), one per Device Work
  job (`job_id`, `device_id`), and one per RPC call (`method`).
- **`#[instrument]` records every argument with `Debug` by default**
  ([docs](https://docs.rs/tracing/0.1.44/tracing/attr.instrument.html)). That
  costs a format per call and can leak secrets. Write
  `#[instrument(skip_all, fields(job_id = %job.id()))]`. Put `skip_all` on every
  `#[instrument]` in Inari.
- **Do not hold `Span::enter()` across `.await`.** The docs warn that the
  guard stays entered while the task yields. Use
  `fut.instrument(span)` or `#[instrument]` on the `async fn`
  ([Span docs](https://docs.rs/tracing/0.1.44/tracing/span/struct.Span.html)).
- **Structured fields, stable names.** `%` for `Display`, `?` for `Debug`.
  Use one field name per concept across crates: `job_id`, `device_id`,
  `client_id`, `error`. Secrets implement a redacting `Debug` (craft standard),
  and `fmt::from_fn` (1.93) builds a redacted view without a wrapper type.
- **Sans-IO cores emit no logs.** Return an `Effect::Log` or a typed event, or
  let the shell log the effect. This keeps cores pure and snapshots stable.

### 5.2 Subscriber layering

One `Registry` with:

1. `reload::Layer<EnvFilter>`: the Agent changes its level through an admin
   RPC without a restart (Mullvad
   [logging.rs L131-L154](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/logging.rs#L131-L154), Firezone in DX §7).
2. A `fmt` layer to a file through `tracing_appender::non_blocking`.
3. In the CLI and in development, a `fmt` layer to stderr.

`non_blocking` drops lines when its buffer is full, and the `WorkerGuard` must
live until exit, or the last lines are lost
([docs](https://docs.rs/tracing-appender/0.2.5/tracing_appender/non_blocking/index.html)).
Bind the guard in `main`, not `_`.

### 5.3 Log files for the Windows service

A Windows service has no console. Mullvad's daemon is the closest analog:

- It rotates the old log file **before** it installs the logger, and keeps one
  rotated file ([logging.rs L65-L73](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/mullvad-daemon/src/logging.rs#L65-L73)).
- It writes through `non_blocking`.

For Inari: write to `%ProgramData%\Inari\logs\agent.log`. The log can name
Devices and Clients, so the directory ACL gives full control to SYSTEM and
Administrators, modify rights to the Agent service SID
(`NT SERVICE\InariAgent`, which writes and rotates the files as LocalService
per [ADR-0044](adr/0044-register-local-administrator-keys-through-the-os.md)),
and no access to interactive users. Rotate at start and by size, and keep a
small fixed count (`max_log_files`, DX §7).
Write a startup failure that happens before the logger exists to the Windows
Event Log through the service control manager's exit code. No analog writes
`tracing` output to the Event Log; evidence for that is thin.

### 5.4 Metrics and OpenTelemetry

| Crate | Latest | Released | Note |
| --- | --- | --- | --- |
| `metrics` | 0.25.1 | 2026-12-01 | 0.25.0 is exactly 7 days old; 0.24.6 is 2026-05-13 |
| `opentelemetry` | 0.33.1 | 2026-10-09 | Pre-1.0; Firezone uses 0.33.1 |
| `tracing-opentelemetry` | 0.34.0 | 2026-09-23 | |

Firezone exports OpenTelemetry metrics because it pools them across all
customers, and it writes rules for units and semantic conventions
([CODING_GUIDELINES.md L163-L172](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L163-L172)).
iroh has its own `iroh-metrics` feature ([iroh Cargo.toml L152](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/Cargo.toml#L152)).

Inari has no fleet collector today. Expose a small set of counters and gauges
(queue depth, jobs by state, Outcome Unknown count, reconnects) through the
Agent's own status RPC and Device Center. Add OpenTelemetry only when the
Controller must aggregate many Agents. Then follow Firezone's rules: a unit on
every instrument, and a denominator for every rate.

---

## 6. CLI and configuration

### 6.1 clap 4

`clap` 4.6.10 (2026-11-24), `clap_complete` 4.6.12 (2026-11-16). uv, ruff, jj,
iroh, Firezone, and Mullvad all use clap 4 (manifests in 2.2).

- Use the derive API ([clap derive reference](https://docs.rs/clap/4.6.10/clap/_derive/index.html)):
  `#[derive(Parser)]` for the root, `#[derive(Subcommand)]` for verbs,
  `#[derive(Args)]` with `#[command(flatten)]` for shared global options.
- Parse into domain types at the edge. A newtype with `FromStr` works as a
  clap value without extra code, so `inari device show <DEVICE_ID>` gets a
  validated `DeviceId`, not a `String`.
- Use `#[derive(ValueEnum)]` for closed choices (`--format text|json`).
- One binary, `inari`, holds `service run`, `service install`, and the user
  commands. `service run` is the only entry the service control manager uses.
- Generate shell completions with `clap_complete` at build or packaging time.

### 6.2 Output

uv and ruff use `anstream` for output with automatic color detection and
Windows console support, and set the color choice once
([uv lib.rs L138](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/crates/uv/src/lib.rs#L138)).
uv styles text with `owo-colors`
([Cargo.toml L119, L221](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/Cargo.toml#L119-L221)).

| Crate | Pin | Note |
| --- | --- | --- |
| `anstream` | 1.0.0 (2026-02-11) | 1.0.1 is 5 days old |
| `anstyle` | 1.0.14 (2026-03-13) | 1.0.15 is 5 days old |
| `owo-colors` | 4.4.2 (2026-11-28) | |

Inari's lints warn on `print_stdout` and `print_stderr`. Do not scatter
`#[expect]`. Put all user output in one `output` module that writes with
`writeln!(anstream::stdout(), ...)` and returns `io::Result`. A broken pipe
then becomes an error, not a panic. Machine output (`--format json`) writes
`serde_json` to the same handle with no color.

### 6.3 Diagnostics rendering

rustc has used `annotate-snippets` for its own errors since 1.94
([R#L877](https://github.com/rust-lang/rust/blob/2510ca87c398873e0812466c40da84f7773771e5/RELEASES.md#L877)).
`annotate-snippets` 0.12.18 (2026-11-11) is maintained by the Rust project.
ruff keeps a fork ([Cargo.toml L22](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/Cargo.toml#L22)).
Use it only to show a config file error with its line. For every other CLI
error, copy jj's `CommandError` shape: a message, the source chain, and hints
([command_error.rs L96-L121](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/cli/src/command_error.rs#L96-L121)).

### 6.4 Configuration and provenance

| Option | Latest | Released | Verdict |
| --- | --- | --- | --- |
| `figment` | 0.10.19 | 2024-05-17 | Records the source of each value, but no release for 31 months. Avoid. |
| `config` (config-rs) | 0.15.27 | 2026-09-30 | Maintained. Inari pins 0.14. It merges layers into one value. |
| Hand-made layers | n/a | n/a | jj, uv, ruff. **Use this.** |

jj keeps every layer and reports `AnnotatedValue { ..., source: ConfigSource }`
for each key ([cli/src/config.rs L112-L121](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/cli/src/config.rs#L112-L121)).
uv, ruff, and jj use `toml` 1.x, and uv and jj use `toml_edit` to write files
([jj Cargo.toml L139-L140](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/Cargo.toml#L139-L140)).
Analogs §Implications notes that Inari's current branch already reports a
source per setting.

For Inari:

1. One `serde` struct per layer with every field `Option<T>`:
   defaults, system file (`%ProgramData%\Inari\agent.toml`), environment,
   CLI flags.
2. Merge into a resolved struct with no `Option` where a default exists, and
   keep a `Source` per key for `inari config show --sources`.
3. Validate into domain types once, at load. A bad value names its source and
   key.
4. Replace `config = "0.14"` and `toml = "0.8"` with `toml` 1.x (DX §9) and
   `jiff` `Span` for durations (DX §9).

---

## 7. API design

The craft standard already decides newtypes for identities, validation at
admission, data-bearing enums, `TryFrom`, `#[must_use]`, narrow visibility, and
"no typestate or builder by reflex". This section adds the concrete choices.

### 7.1 Newtypes: hand-written

uv validates in a constructor, `FromStr`, and a custom `Deserialize`, so an
invalid `PackageName` cannot exist
([package_name.rs L32-L100](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/crates/uv-normalize/src/package_name.rs#L32-L100)).
`nutype` 0.8.0 (2026-09-20) generates the same with a macro. No surveyed
project uses it. Write newtypes by hand; serde's
`#[serde(try_from = "String")]` removes the custom `Deserialize`
([serde container attributes](https://serde.rs/container-attrs.html#try_from)).

```rust
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdempotencyKey(Box<str>);

impl TryFrom<String> for IdempotencyKey {
    type Error = InvalidIdempotencyKey;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let valid = (1..=128).contains(&value.len())
            && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        valid.then(|| Self(value.into_boxed_str())).ok_or(InvalidIdempotencyKey)
    }
}
```

### 7.2 Builders and typestate

iroh's `Endpoint::builder(preset)` returns a hand-written `Builder` with
setter methods and an `async fn bind`
([endpoint.rs L131, L992](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/endpoint.rs#L992)).
Inari's SDK client has the same shape. Write the builder by hand. `bon`
3.10.3 (2026-10-23) is active, but a hand-written builder with five or six
options costs less than a proc macro. Use typestate only for a sequence that
is wrong to call out of order and that does not depend on network events
(craft standard).

### 7.3 `impl Trait` in return position

- Return `impl Iterator` or `impl Future` from inherent methods to hide the
  type. Add `+ use<..>` when the result must not borrow `self` (1.3).
- In public SDK traits, prefer an associated type or a concrete type when
  callers may need extra bounds (the 1.75 blog explains why).
- Do not return `impl Trait` across the FFI or wasm-bindgen boundary.

### 7.4 `#[non_exhaustive]` policy for the SDK

The attribute has effect only outside the defining crate
([Reference](https://doc.rust-lang.org/reference/attributes/type_system.html)).

| Item | Policy |
| --- | --- |
| Public error enums | `#[non_exhaustive]` (iroh does this on its public errors) |
| Public event enums that the Agent can extend (`AgentEvent`, `JobState`) | `#[non_exhaustive]` |
| Public structs that the SDK returns | Private fields and getters, or `#[non_exhaustive]` |
| Public config structs that callers build | A builder or `Default` plus setters; not literal construction |
| Internal enums and wire enums | Exhaustive (craft standard) |

This works with Inari's `wildcard_enum_match_arm` lint. For a foreign
`#[non_exhaustive]` enum, Clippy stays quiet when the match lists every known
variant and ends with `_`. When a dependency adds a variant, the lint fires
again ([clippy match_wild_enum.rs L144-L165](https://github.com/rust-lang/rust-clippy/blob/8dd53dacaae4d6482dac90e01f045fe6f735a14c/clippy_lints/src/matches/match_wild_enum.rs#L144-L165)).
So list every variant, then add `_`.

### 7.5 Sealed traits and visibility

- Seal a public trait that callers use but must not implement, such as a
  marker for protocol versions ([API guidelines C-SEALED](https://rust-lang.github.io/api-guidelines/future-proofing.html)).
  A private supertrait in a private module is enough.
- In the SDK, set `#![deny(missing_docs, unreachable_pub)]` (iroh, DX §8).
  `unreachable_pub` forces `pub(crate)` where an item has no outside caller.
- In binaries, turn on `dead_code_pub_in_binary` (1.97, see 1.4).

---

## Adopt / Avoid

### Adopt

- `async fn` in traits, declared as `-> impl Future<Output = T> + Send` where
  the Agent spawns. A hand-written boxed-future trait for `dyn` (iroh).
- Let chains, `if let` guards, `use<..>`, `assert_matches!`, the `!` type,
  `bool::ok_or`, `Option::is_none_or`, `extract_if`, `Vec::push_mut`.
- `File::lock` for one Agent per data directory. `cfg_select!` instead of
  `cfg-if`. `LazyLock` and `OnceLock` instead of `once_cell`. `DropGuard`
  instead of `scopeguard`.
- `#[expect(lint, reason = "...")]` only. `dead_code_pub_in_binary` in binaries.
  `#[diagnostic::on_unimplemented]` on SDK traits that callers implement.
- `thiserror` 2 enums with recovery data in fields in the SDK; `n0-error` at
  the iroh boundary; `anyhow` with `.context` in `main` only. Handle an error once.
- One `CancellationToken` tree and one `TaskTracker`; `JoinSet` for scoped
  fan-out; bounded `mpsc` actors; a dedicated thread for the SQLite actor.
- proptest state-machine tests and insta effect snapshots on every sans-IO
  core; a seeded simulation; `cargo afl` on decoders; weekly `cargo-mutants`.
- `#[instrument(skip_all, fields(..))]`; spans per session, job, and call;
  `reload` `EnvFilter`; `non_blocking` file layer with the guard held in `main`;
  rotate at start (Mullvad).
- clap 4 derive with domain newtypes as values; one `output` module on
  `anstream`; jj-style `CommandError` with hints; hand-made config layers with a
  source per key, on `toml` 1.x.
- Hand-written newtypes with `#[serde(try_from)]`; hand-written builders;
  `#[non_exhaustive]` on public SDK errors and events; sealed traits where
  callers must not implement; `unreachable_pub` in the SDK.

### Avoid

- Nightly features: return type notation, async fn in `dyn`, `gen` blocks,
  `try` blocks, `Error::provide`, async drop, TAIT, trait aliases.
- `#[async_trait]` on new traits; `trait-variant` unless one trait must serve
  both wasm32 and native.
- `snafu`, `error-stack`, `exn` (no analog uses them); `anyhow` or `AnyError`
  in a public SDK signature; `color-eyre` and `miette` (no release for 18 months
  or more).
- `tokio::select!` over futures that are not cancellation-safe; `timeout`
  around physical Device output; `spawn_blocking` for the long-lived SQLite
  connection; unbounded channels.
- `Span::enter()` across `.await`; `#[instrument]` without `skip_all`;
  OpenTelemetry before a Controller needs fleet metrics.
- `figment` (no release for 31 months); `cargo-fuzz` (nightly); `divan` (no
  release for 20 months); `nutype`, `bon`, and typestate by reflex; loom and
  shuttle without a custom lock-free structure.
- `{integer}::strict_*` in production code (it panics); the allocator API.
- Crates younger than 7 days: `afl` 0.19.2, `shuttle` 0.9.11, `anstream`
  1.0.1, `anstyle` 1.0.15, `metrics` 0.25.1. Pin the previous release.

## Source revisions

| Source | Commit | Date |
| --- | --- | --- |
| rust-lang/rust `RELEASES.md` | `2510ca87c398873e0812466c40da84f7773771e5` | 2026-12-04 |
| rust-lang/edition-guide | `ab8544aeed7b792984366aa122ac19bd47ad9a2f` | 2026-08-25 |
| rust-lang/rust-clippy | `8dd53dacaae4d6482dac90e01f045fe6f735a14c` | 2026-12-04 |
| n0-computer/iroh (1.6.0) | `a1947ee205ef9ba41233a14b01896a5a220a2cb3` | 2026-12-04 |
| n0-computer/n0-error | `cab271852b8c288d3081c2fc24c1843f6b15a863` | 2026-12-04 |
| tokio-rs/tokio | `d64421a1fcd56d17b6a6347935246fbd22052b74` | 2026-12-02 |
| astral-sh/uv | `03d0f8f8fec327067e9295136b3308018d76faee` | 2026-12-04 |
| astral-sh/ruff | `1c3067871d09b97268840b99f1e051011dfe3035` | 2026-12-06 |
| jj-vcs/jj | `6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a` | 2026-12-05 |
| rust-lang/rust-analyzer | `ab4c80c6aaef780c7f046b53bf5ecb54be4715ea` | 2026-12-05 |
| firezone/firezone | `f52a55df08ed78e006e990405985911709e2bf29` | 2026-12-06 |
| mullvad/mullvadvpn-app | `7290ea8735ae30ee0320255d147d9856037b4720` | 2026-12-04 |

Crate versions and dates: crates.io API, 2026-12-07. Tracking-issue status:
GitHub issues API, 2026-12-07. Docs: docs.rs pages pinned to the versions named
in each section.
