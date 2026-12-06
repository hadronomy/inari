# Rust developer experience for Inari

> Supporting research. It updates the `rust-craft` skill baseline
> (`references/workspace.md`, `testing.md`, `crates.md`, `cli.md`,
> `shipping.md`, `errors.md`, `async.md`). It does not change a repository file.

Checked 2026-12-06. Every repository link is a permalink to the commit listed in
[Source revisions](#source-revisions). Crate versions come from the crates.io API
on the same day.

## Recommendation

Adopt a small, enforced Rust tool set before the Rust Agent lands:

1. Pin the exact toolchain and declare an MSRV.
2. Add one inherited workspace lint table, a `clippy.toml` with
   `disallowed-methods`, and `CARGO_BUILD_WARNINGS=deny` in CI.
3. Use `cargo-nextest` with a checked-in `.config/nextest.toml`, `insta` for
   snapshots, and one integration-test binary per crate.
4. Add `cargo-deny`, `cargo-shear`, `typos`, `zizmor`, and a 7-day dependency
   cooldown in `.cargo/config.toml`.
5. Give `just` one gate recipe, and make every generator run in check mode in tests.
6. Replace `chrono` and `humantime-serde` with `jiff`. RustSec now marks both
   unmaintained.

Do not adopt Cranelift, wild, cargo-hakari, bacon, or sccache now. Cranelift
needs nightly, and wild supports only Linux. No surveyed repository checks in
configuration for cargo-hakari or bacon. Inari's `mbx` already does the work of
sccache.

## Baseline conflicts

| Baseline claim | Current evidence | Action |
| --- | --- | --- |
| Rust 1.98 is current (`sources.md`) | uv, ruff, zed, firezone, mullvad pin 1.100.0; oxc pins 1.100.1 ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/rust-toolchain.toml#L1-L2), [oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/rust-toolchain.toml#L1-L3)) | Update to 1.100 |
| `[profile.dev] debug = false` (`workspace.md`) | uv and ruff use `debug = "line-tables-only"`; uv measured 20% faster than full debug info and keeps backtrace lines ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/Cargo.toml#L475-L480), [ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/Cargo.toml#L350-L357)) | Prefer `line-tables-only`; keep `false` only where oxc's trade-off applies |
| Use mold on Linux, lld on macOS (`workspace.md`) | Rust 1.90 made LLD the default on `x86_64-unknown-linux-gnu` ([Rust 1.90](https://blog.rust-lang.org/2025/09/18/Rust-1.90.0/)). oxc opts out ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/.cargo/config.toml#L39-L42)). Windows repos set `linker = "rust-lld"` ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.cargo/config.toml#L1-L12), [rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/.cargo/config.toml#L1-L10), [firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/.cargo/config.toml#L1-L10), [Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/.cargo/config.toml#L1-L8)) | Drop the Linux and macOS snippets; add Windows `rust-lld` after a link test |
| `RUSTFLAGS=-Dwarnings` in CI (`workspace.md`) | Cargo 1.97 stabilized `build.warnings` ([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html#buildwarnings)). uv and oxc use `CARGO_BUILD_WARNINGS=deny` ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/workflows/check-lint.yml#L117-L121), [oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/justfile#L56-L63)). A `RUSTFLAGS` change invalidates the build cache; zed explains this ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/.cargo/ci-config.toml#L1-L16)) | Use `CARGO_BUILD_WARNINGS=deny` |
| `chrono` is "soft-deprecated" (`crates.md`) | [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) marks `chrono` unmaintained; [RUSTSEC-2026-0542](https://rustsec.org/advisories/RUSTSEC-2026-0542.html) marks `humantime` unmaintained. iroh ignores both in `deny.toml` ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/deny.toml#L1-L31)) | Treat `chrono` as banned for new code |
| `color-eyre` and `miette` as defaults (`crates.md`, `errors.md`) | Last releases 2025-05-30 and 2025-04-27. iroh uses `n0-error` 1.0 ([n0-error](https://github.com/n0-computer/n0-error/blob/cab271852b8c288d3081c2fc24c1843f6b15a863/README.md#L11-L50)) | Keep `miette` for CLI spans; prefer `n0-error` or `thiserror` near iroh |
| `pedantic` group on, then allow (`workspace.md`) | uv and ruff do that ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/Cargo.toml#L439-L470)). jj and firezone list individual lints instead ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/Cargo.toml#L171-L203), [firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/Cargo.toml#L327-L340)) | Both work; Inari picks the explicit list (see [Lints](#3-lints-and-formatting)) |
| `tokio::select!` with care (`async.md`) | firezone forbids `select!` macros ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L55-L64)) | Keep the baseline; note the stricter option |
| No supply-chain cooldown (`shipping.md`) | Cargo 1.100 adds `registry.global-min-publish-age` ([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html#registryglobal-min-publish-age)); mullvad sets 7 days, biome 3 days ([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/.cargo/config.toml#L11-L16), [biome](https://github.com/biomejs/biome/blob/2782fe170d2b8dce2c7f30d557f25dbf1f68c90e/.cargo/config.toml#L43-L45)) | Add 7 days |

## Inari today

- `rust-toolchain.toml` floats on `stable`. `Cargo.toml` has no `rust-version`.
- No `[workspace.lints]`, `clippy.toml`, `.config/nextest.toml`, `deny.toml`, or
  typos configuration exists.
- `justfile` `lint` and `check` call `cargo`, but `AGENTS.md` requires `mbx`.
- CI already pins actions by SHA, runs `mbx` through `jdx/mr-boxington-action`,
  and produces a Syft SBOM and signed MSIX (`release.yaml`, `deploy/windows/build.ps1`).
- `[profile.release]` sets `incremental = true` and `lto = true`. Of the
  surveyed repositories, only Rune sets release `incremental`. Its release build
  is "for looking at an app"; benchmarks use a separate `perf` profile
  ([Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/Cargo.toml#L306-L341)).
- `chrono`, `humantime-serde`, `toml = "0.8"`, and `config = "0.14"` are direct dependencies.

## 1. Inner development loop

- **Debug info.** uv measured a 20% faster edit-build-test loop ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/Cargo.toml#L475-L480)).
  Reason: backtraces keep file and line; link time drops.

  ```toml
  [profile.dev]
  debug = "line-tables-only"
  ```

- **Optimize hot dependencies only.** ruff and oxc set
  `[profile.dev.package.insta] opt-level = 3` ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/Cargo.toml#L350-L357), [oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/Cargo.toml#L312-L330)).
  jj sets `opt-level = 3` on `[profile.dev.package."*"]` ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/Cargo.toml#L205-L210)); measure the
  clean-build cost before you copy that wildcard.
- **Build scripts and proc macros.** zed mirrors dev settings into `build-override`
  ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/Cargo.toml#L1087-L1099)). Reason: "without this cargo will compile ~400 crates twice".
- **Linkers.** LLD is the default on `x86_64-unknown-linux-gnu` since Rust 1.90
  ([Rust 1.90](https://blog.rust-lang.org/2025/09/18/Rust-1.90.0/)). On Windows MSVC, jj, rust-analyzer, firezone, and Rune use the
  bundled linker ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/.cargo/config.toml#L1-L10), [Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/.cargo/config.toml#L1-L8)). Reason: faster
  links with no extra install. oxc opts out of LLD on Linux because it breaks its build
  ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/.cargo/config.toml#L39-L42)), so test first.

  ```toml
  [target.x86_64-pc-windows-msvc]
  linker = "rust-lld"
  ```

- **Not now.** Cranelift is nightly-only and needs `-Zcodegen-backend` ([cg_clif](https://github.com/rust-lang/rustc_codegen_cranelift/blob/main/Readme.md)).
  wild supports Linux only ([wild](https://github.com/davidlattimore/wild)). No surveyed repository has a workspace-hack
  crate or a `bacon.toml`; oxc uses `watchexec` through `just watch` ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/justfile#L87-L91)).
  zed and iroh use sccache. Inari uses `mbx`, which shares compiled work across worktrees
  and saves the CI cache only from default-branch pushes ([mbx](https://github.com/jdx/mr-boxington)).
- **Do not route `cargo` through `mbx` in `mise.toml`.** mise does this for its own repository
  ([mise](https://github.com/jdx/mise/blob/513abdb50314cf711f1e83c8f03ce3893bd1334f/mise.toml#L36-L38)).
  In Inari, most CI jobs install only some mise tools, so a `[wrappers.cargo]` entry breaks
  every job without `mbx`. The `justfile` and `AGENTS.md` write `mbx` explicitly instead.

- **Editor settings in the repository.** oxc checks in
  `"rust-analyzer.cargo.features": "all"` "matching the `ck` and `lint` aliases ... CI
  use" ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/.vscode/settings.json#L17-L23)). ruff sets `"rust-analyzer.check.command": "clippy"`
  ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/.vscode/settings.json#L1-L6)).
- **Timings.** `cargo build --timings` is stable. `cargo report timings` is nightly
  (`-Zbuild-analysis`) ([Cargo unstable](https://doc.rust-lang.org/cargo/reference/unstable.html)).

## 2. Task runners and code generation

**One gate recipe.** oxc's `just ready` fails on a dirty tree, regenerates, formats,
checks, and tests ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/justfile#L36-L42)). mise has `[ci] depends = ["format", "build",
"test"]` ([mise](https://github.com/jdx/mise/blob/513abdb50314cf711f1e83c8f03ce3893bd1334f/tasks.toml#L7-L9)). Reason: an agent and a human get the CI verdict from
one command.

```just
ready:
  git diff --exit-code --quiet
  pnpm install
  cargo lintgen
  just fmt
  just check
  just test
```

**Aliases.** rust-analyzer and oxc put `xtask`, `lint`, and `codegen` aliases in
`.cargo/config.toml` ([rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/.cargo/config.toml#L1-L10), [oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/.cargo/config.toml#L1-L12)). oxc: "Do not
append `--` or it will break IDEs".

**xtask, just, or mise.** rust-analyzer, helix, zed, and biome use a Rust `xtask`;
zed even generates its workflows from it ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/.github/workflows/run_tests.yml#L1-L2)). oxc, biome, and Inari use
`just`. Keep `just` as the entry point. Use `xtask` only for logic that needs Rust types,
such as schema code generation.

**Generators have a check mode.** rust-analyzer's generator panics in CI with "run
`cargo xtask codegen {cg}` locally and commit the updated files" ([rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/xtask/src/codegen.rs#L186-L212)).
ruff gives every generator `Mode::{Write, Check, DryRun}` ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/crates/ruff_dev/src/generate_all.rs#L14-L33)) and runs
check mode as a unit test ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/crates/ruff_dev/src/generate_json_schema.rs#L62-L70)). Reason: the normal test run catches drift.

```rust
fn test_generate_json_schema() -> Result<()> {
    let mode = if env::var("RUFF_UPDATE_SCHEMA").as_deref() == Ok("1") {
        Mode::Write
    } else {
        Mode::Check
    };
    main(&Args { mode })
}
```

**expect-test or insta.** rust-analyzer uses `expect-test` with `UPDATE_EXPECT=1`
([rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/AGENTS.md#L39-L60)). uv, ruff, biome, and oxc use `insta`. Choose `insta`: it
has a review tool, redactions, and pending files.

## 3. Lints and formatting

**Workspace lint table.** firezone's list fits a networked service ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/Cargo.toml#L327-L340)).
mullvad adds `allow_attributes = "warn"` and `undocumented_unsafe_blocks = "warn"`
([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/Cargo.toml#L214-L224)). Reason: one policy, inherited with `[lints] workspace = true`.

```toml
[workspace.lints.clippy]
dbg_macro = "warn"
print_stdout = "warn"
print_stderr = "warn"
unnecessary_wraps = "warn"
unused_async = "warn"
wildcard_enum_match_arm = "warn" # Ensures we match on all combinations of `Poll`, ...
redundant_clone = "warn"
unwrap_in_result = "warn"
unwrap_used = "warn"
```

tokio and iroh declare custom cfgs with `unexpected_cfgs = { level = "warn", check-cfg =
[...] }` ([tokio](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/Cargo.toml#L28-L39), [iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/Cargo.toml#L28-L62)).

**`clippy.toml` bans the API that breaks an invariant.** uv bans `std::fs` for its own
wrappers ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/clippy.toml#L44-L110)). zed bans blocking `std::process::Command` and
`smol::Timer::after` ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/clippy.toml#L1-L13)). firezone bans
`tracing::subscriber::set_global_default` ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/clippy.toml#L1-L9)). Rune bans wall clocks so
headless runs use a virtual clock ([Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/clippy.toml#L1-L11)). Reason: the `reason` teaches the fix
at the error site.

```toml
disallowed-methods = [
  { path = "std::time::Instant::now", reason = "use rune_core::time::now (or rune::time::now) for wasm/headless clocks" },
]
```

**`#[expect]` over `#[allow]`.** uv and firezone require it ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/AGENTS.md#L18-L36),
[firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/CODING_GUIDELINES.md#L55-L64)); mullvad enforces it with `allow_attributes` ([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/Cargo.toml#L214-L224)).

**Cargo lints.** zed and ruff have `[workspace.lints.cargo]` tables ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/Cargo.toml#L1183-L1186),
[ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/Cargo.toml#L325-L328)). `unused_dependencies` still needs `-Zcargo-lints`
([Cargo changelog](https://doc.rust-lang.org/cargo/CHANGELOG.html)); zed uses `cargo-shear` instead.

**Unused dependencies.** uv and ruff run `cargo shear --deny-warnings` in CI
([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/workflows/check-lint.yml#L158-L236)). oxc runs `cargo shear --fix` in `just fmt` ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/justfile#L66-L68)).
mullvad lists false positives under `[workspace.metadata.cargo-shear] ignored`
([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/Cargo.toml#L250-L254)).

**Typos and TOML.** uv keeps `_typos.toml`; ruff runs typos and zizmor in pre-commit
([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/.pre-commit-config.yaml#L40-L67)). biome and mise format TOML with `tombi`. Inari's `taplo` works,
but `taplo-cli` has had no release since 2025-05-23.

**cargo-deny.** uv allow-lists crates that may run build scripts ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.cargo/deny.toml#L19-L26)). iroh
denies `native-tls` and `openssl` and denies yanked crates ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/deny.toml#L1-L31)). Reason:
supply-chain policy becomes a failing check.

```toml
[bans.build]
allow-build-scripts = [
    "anyhow",
    # ...
]
```

**cargo-semver-checks.** tokio runs it in CI ([tokio](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/.github/workflows/ci.yml#L504-L522)); iroh tunes its lints
in workspace metadata ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/Cargo.toml#L28-L62)). Inari needs it for the published SDK only.

## 4. Testing

**nextest configuration.** uv ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.config/nextest.toml#L1-L33)). Reason: deadlocks fail fast, and CI
gets JUnit output.

```toml
[profile.default]
# Mark tests that take longer than 10s as slow.
# Terminate after 120s as a stop-gap measure to terminate on deadlock.
slow-timeout =  { period = "10s", terminate-after = 12 }

[profile.ci]
status-level = "skip"
final-status-level = "slow"
failure-output = "immediate-final"
fail-fast = false

[profile.ci.junit]
path = "junit.xml"

[test-groups]
serial = { max-threads = 1 }
```

- zed puts `package(db)` tests in a `max-threads = 1` group and starts the slowest tests
  first with `priority` ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/.config/nextest.toml#L1-L16)).
- iroh gives network tests that need isolation `threads-required = 32` and keeps
  network-namespace tests in a `patchbay` profile ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/.config/nextest.toml#L1-L26)).
- No surveyed nextest file sets `retries`. Fix flakes; do not hide them.
- uv shards Windows tests with `--partition hash:${{ matrix.partition }}/3`
  ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/workflows/test.yml#L244-L320)). zed runs only reverse dependencies of changed packages with an
  `rdeps()` filter ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/.github/workflows/run_tests.yml#L104-L111)).

**One integration-test binary per crate.** jj sets `autotests = false`, declares one
`runner` test, and guards against forgotten files ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/cli/Cargo.toml#L5-L65), [jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/cli/tests/runner.rs#L1-L13)).
helix does the same behind an `integration` feature ([helix](https://github.com/helix-editor/helix/blob/ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/.cargo/config.toml#L1-L16)). Reason: each
file in `tests/` links the whole crate; one binary links once.

```rust
#[test]
fn test_no_forgotten_test_files() {
    let test_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    testutils::assert_no_forgotten_test_files(&test_dir);
}

mod test_abandon_command;
```

**Snapshots in CI.** uv sets `INSTA_UPDATE: new` and `INSTA_PENDING_DIR` and uploads
pending snapshots when tests fail ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/workflows/test.yml#L106-L127)). ruff tells agents to run with
`INSTA_FORCE_PASS=1 INSTA_UPDATE=always`, then "always review the contents of any
snapshots" ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/AGENTS.md#L67-L120)). For the `usage-rs` CLI, use `insta-cmd`, as ruff
does ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/Cargo.toml#L140-L141)), so CLI and library snapshots share one review tool.

**Network determinism.** No surveyed repository uses `turmoil`. firezone runs sans-IO
state machines in a deterministic simulation: "With the same RNG seeds and clock anchor,
the same input always produces the same run" ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/tests/simulation/README.md#L1-L10)). iroh tests real
endpoints in Linux network namespaces with `patchbay` 0.8 ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/Cargo.toml#L140-L143)).
turmoil needs code that uses its `net` types, and iroh opens its own UDP sockets. Put
Inari's protocol logic in sans-IO code and test transport with patchbay.

**Other checkers.** tokio runs loom only for PRs with a label such as `R-loom-sync`
([tokio](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/.github/workflows/loom.yml#L14-L56)) and Miri through `cargo miri nextest run` ([tokio](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/.github/workflows/ci.yml#L417-L438)).
firezone runs `cargo llvm-cov ... --lcov` ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/.github/workflows/_rust.yml#L89)). No surveyed
repository runs `cargo-mutants` in CI. tokio checks `-Z minimal-versions` with
`cargo hack` ([tokio](https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/.github/workflows/ci.yml#L799-L830)); apply that to the SDK only.

## 5. Continuous integration

- **Warnings:** `CARGO_BUILD_WARNINGS: deny` on the Clippy step ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/workflows/check-lint.yml#L117-L121)).
  zed explains why `RUSTFLAGS` is the wrong tool ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/.cargo/ci-config.toml#L1-L16)).
- **Merge queue:** jj triggers on `pull_request` and `merge_group`, fails fast only in the
  queue, and gates it with one `required-checks` job ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/workflows/ci.yml#L1-L111), [jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/workflows/ci.yml#L345-L374)). uv
  has one `required-checks-passed` job ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/workflows/ci.yml#L409-L451)). Reason: branch protection names
  one stable check.
- **Least privilege:** jj sets `permissions: {}` and `persist-credentials: false`
  ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/workflows/ci.yml#L1-L111)). uv runs `zizmorcore/zizmor-action` and forbids some third-party actions
  ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/zizmor.yml#L1-L14)).
- **Tools:** jj and iroh install nextest with `taiki-e/install-action`; uv forbids that
  action ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/zizmor.yml#L1-L14)). Inari installs through `mise-action`, so add tools to `mise.toml`.
- **Cache:** `Swatinem/rust-cache@v2` caches dependencies only and sets
  `CARGO_INCREMENTAL=0` ([rust-cache](https://github.com/Swatinem/rust-cache)). Inari has `mbx`; keep one cache.
- **Matrix:** jj tests Linux x86_64 and aarch64, macOS, and Windows x86_64 and aarch64
  ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/workflows/ci.yml#L1-L111)). jj keeps a CI-only Cargo config with mold and no debug info
  ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.cargo/config-ci.toml#L1-L9)).
- **Dependency growth:** jj fails CI when `Cargo.lock` passes a package limit
  ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/workflows/ci.yml#L322-L342)).
- **Updates:** jj groups all Cargo updates weekly with `cooldown: default-days: 7`
  ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/dependabot.yml#L1-L16)). uv delays MSRV bumps with `minimumReleaseAge: "85 days"`, two
  Rust releases ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/.github/renovate.json5#L95-L102)).
- **Cooldown in Cargo:** respected from Cargo 1.100 ([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html#registryglobal-min-publish-age)).
  mullvad ([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/.cargo/config.toml#L11-L16)):

  ```toml
  [registry]
  global-min-publish-age = "7 days"
  ```

## 6. Release and packaging

- **Keep Tegami.** `dist` builds shell, PowerShell, npm, Homebrew, and MSI installers,
  not MSIX ([dist](https://axodotdev.github.io/cargo-dist/book/installers/index.html)). `release-plz` targets crates.io.
- **MSIX.** Keep `makeappx.exe` and `signtool.exe`. Microsoft's `winapp` CLI has a Rust
  MSIX guide but is in public preview ([winapp](https://learn.microsoft.com/windows/apps/dev-tools/winapp-cli/guides/rust)).
- **Reproducible Windows binaries.** mullvad ([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/.cargo/config.toml#L68-L73)). Reason: `/Brepro`
  removes the link timestamp; `/PDBALTPATH` removes the local path. `trim-paths` is still
  unstable ([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/.cargo/config.toml#L91-L99)). `+crt-static` removes the `vcruntime140.dll` dependency
  ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.cargo/config.toml#L1-L12)).

  ```toml
  [target.x86_64-pc-windows-msvc]
  rustflags = [
    "-Ctarget-feature=+crt-static",
    "-Clink-arg=/Brepro",
    "-Clink-arg=/PDBALTPATH:%_PDB%",
  ]
  ```

- **SBOM.** `cargo auditable build --release` embeds the dependency list in under 4 kB;
  Syft 1.15 and later reads it ([cargo-auditable](https://github.com/rust-secure-code/cargo-auditable)). Inari already runs Syft.
  mullvad installs `cargo-cyclonedx` 0.5.9 by checksum ([mullvad](https://github.com/mullvad/mullvadvpn-app/blob/7290ea8735ae30ee0320255d147d9856037b4720/building/install-cyclonedx.sh#L1-L18)).
- **Release profile.** uv uses `codegen-units = 1`, `strip = true`, `lto = "fat"`,
  `panic = "abort"` ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/Cargo.toml#L482-L487)). Inari ships its release build in the MSIX, so
  remove `incremental = true`. For a fast optimized local build, add a separate profile,
  as Rune does ([Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/Cargo.toml#L306-L341)).
- **PyO3 wheels.** Use `pyo3 = { version = "0.30", features = ["abi3-py310"] }`. maturin
  builds one stable-ABI family per build; free-threaded CPython 3.14 gets a
  version-specific wheel ([maturin](https://www.maturin.rs/bindings.html)). iroh's own Python bindings use UniFFI
  with maturin ([iroh-ffi](https://github.com/n0-computer/iroh-ffi/blob/66a8d619a4d791d458d582f312df6e0ab42bc541/pyproject.toml#L19-L20)).
- **WebAssembly.** `wasm-bindgen` lives in the `wasm-bindgen` organization and points to
  `wasm-bindgen-cli` ([wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen)). Pin the CLI to the crate version, as
  biome does ([biome](https://github.com/biomejs/biome/blob/2782fe170d2b8dce2c7f30d557f25dbf1f68c90e/justfile#L13-L17)). iroh runs wasm tests with
  `runner = "wasm-bindgen-test-runner"` ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/.cargo/config.toml#L1-L10)).

## 7. Observability

- **One init function.** firezone bans `set_global_default` and routes setup through
  `firezone_logging::init` ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/clippy.toml#L1-L9)).
- **Reloadable filter with quiet defaults.** firezone prefixes `RUST_LOG` with
  `IRRELEVANT_CRATES` (`rustls=warn,h2=info,...`) and wraps `EnvFilter` in
  `reload::Layer` ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/libs/logging/src/lib.rs#L116-L148)).
- **Level rules.** firezone's `AGENT.md` defines each level, for example "Anything that is
  triggered by individual network packets MUST be on `TRACE` level" ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/AGENT.md#L24-L56)).
- **Files.** `tracing-appender` has `max_log_files` and `latest_symlink` on
  `RollingFileAppender::builder()` ([tracing-appender](https://docs.rs/tracing-appender/latest/tracing_appender/rolling/struct.Builder.html)). firezone does not
  rotate during a process, to avoid Apple store privacy alerts ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/libs/logging/src/file.rs#L1-L16)).
- **tokio-console.** Needs `--cfg tokio_unstable`, `console_subscriber::init()`, and
  `tokio=trace,runtime=trace` ([console](https://github.com/tokio-rs/console)). zed and helix set `tokio_unstable` for
  all builds ([zed](https://github.com/zed-industries/zed/blob/344bcda06a42124147911e689684d48a8853ef6b/.cargo/config.toml#L1-L3), [helix](https://github.com/helix-editor/helix/blob/ffcec2edeb996a0169ca50e5d3e707cf1a1fb4b4/.cargo/config.toml#L1-L16)). Inari: dev feature only.
- **Profiling.** firezone sets `-C force-frame-pointers=yes` on Linux ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/.cargo/config.toml#L1-L10)).
- **Panics.** Keep `human-panic` for user binaries. Services log panics through `tracing`.

## 8. Documentation

- **ARCHITECTURE.md.** oxc and Rune keep one at the root. Keep Inari's as the crate map.
- **AGENTS.md plus a pointer.** ruff's `CLAUDE.md` contains only `@AGENTS.md`.
  rust-analyzer's `AGENTS.md` links its guides and adds rules ([rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/AGENTS.md#L39-L60)).
- **`missing_docs` scope.** iroh sets `#![deny(missing_docs, rustdoc::broken_intra_doc_links,
  unreachable_pub)]` in the public crate only ([iroh](https://github.com/n0-computer/iroh/blob/a1947ee205ef9ba41233a14b01896a5a220a2cb3/iroh/src/lib.rs#L265)). Apply it to the SDK.
- **README as a doctest.** n0-error ([n0-error](https://github.com/n0-computer/n0-error/blob/cab271852b8c288d3081c2fc24c1843f6b15a863/src/lib.rs#L103-L106)):

  ```rust
  /// Ensure the code in the README compiles
  #[cfg(doctest)]
  #[doc = include_str!("../README.md")]
  mod readme_doctest {}
  ```

- **Rustdoc gate.** jj runs `cargo doc --workspace --no-deps` with
  `RUSTDOCFLAGS: "--deny warnings"`, and `cargo test --workspace --doc` ([jj](https://github.com/jj-vcs/jj/blob/6012eecc6b5e4db56e60a14e47ff2e20fa5a1a3a/.github/workflows/ci.yml#L1-L111)).
  nextest does not run doctests.
- **Docs for agents.** mise generates `llms.txt` as a task ([mise](https://github.com/jdx/mise/blob/513abdb50314cf711f1e83c8f03ce3893bd1334f/tasks.toml#L159-L178)).

## 9. Crate choices (December 2026)

| Need | Choice | Evidence |
| --- | --- | --- |
| Date and time | `jiff` 1.1.0 | 1.x released; firezone simulation uses it; `chrono` is unmaintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)) |
| Duration in config | `jiff` `Span` friendly format | Replaces unmaintained `humantime-serde` ([jiff](https://docs.rs/jiff/latest/jiff/fmt/friendly/index.html)) |
| Errors near iroh | `n0-error` 1.0.3 | Call-site locations through the chain; iroh uses it ([n0-error](https://github.com/n0-computer/n0-error/blob/cab271852b8c288d3081c2fc24c1843f6b15a863/README.md#L11-L50)) |
| Errors elsewhere | `thiserror` 2 | Unchanged |
| CLI diagnostics | `miette` 7.6 | No release since 2025-04; keep it optional |
| Concurrent map | `papaya` 0.2.5 | Pre-1.0; only on a measured read-heavy path |
| Serialization | `serde` | `facet` is 0.46 with low use; do not adopt |
| Task shutdown | `tokio-util` `TaskTracker` + `CancellationToken` | Unchanged |
| Local SQL | `sqlx` 0.9 (in tree) | Add `rusqlite` 0.43 only for a synchronous embedded store |
| TOML | `toml` 1.x | helix uses 1.1; Inari pins 0.8 |

## 10. Agent-friendly DX

The common pattern: deterministic commands, written rules, and checks that fail.

- **Narrow commands first.** rust-analyzer: "Start with the narrowest relevant test"
  ([rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/AGENTS.md#L39-L60)). firezone: "Leave release builds and full-workspace
  rebuilds to CI" ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/AGENT.md#L5-L22)). uv: "NEVER perform builds with the release
  profile" ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/AGENTS.md#L18-L36)).
- **Lockfile.** uv: "ALWAYS use `cargo update --precise`" ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/AGENTS.md#L18-L36)). firezone:
  "Don't regenerate `Cargo.lock`" ([firezone](https://github.com/firezone/firezone/blob/f52a55df08ed78e006e990405985911709e2bf29/rust/AGENT.md#L5-L22)).
- **Failures.** uv: "NEVER assume clippy warnings or test failures are pre-existing"
  ([uv](https://github.com/astral-sh/uv/blob/03d0f8f8fec327067e9295136b3308018d76faee/AGENTS.md#L18-L36)).
- **Generated code.** rust-analyzer: "Edit the generator rather than generated output"
  ([rust-analyzer](https://github.com/rust-lang/rust-analyzer/blob/ab4c80c6aaef780c7f046b53bf5ecb54be4715ea/AGENTS.md#L39-L60)).
- **Snapshots.** Review every changed snapshot and check `.pending-snap` files
  ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/AGENTS.md#L67-L120)).
- **Structural search.** oxc tells agents to use `ast-grep --lang rust` ([oxc](https://github.com/oxc-project/oxc/blob/9116f9dc008f98f3cabc4303889845c8935f5a6e/AGENTS.md#L60)).
- **Session setup.** ruff's `.claude/settings.json` runs a `SessionStart` hook that
  installs Clippy and rustfmt ([ruff](https://github.com/astral-sh/ruff/blob/1c3067871d09b97268840b99f1e051011dfe3035/.claude/settings.json#L1-L25)).
- **Headless GUI.** Rune debug builds have `--snap out.png`, `--tree tree.json`, and
  `App::headless_runtime` on a virtual clock ([Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/crates/rune/README.md#L339-L361)). Device Center on Rune
  gets screenshot and element-tree checks with no display server.
- **Size limits.** Rune caps Rust files at 800 non-test lines; exceptions only go down
  ([Rune](https://github.com/anomalyco/rune/blob/a047e5711b0e1c18f5b81edc9cc48850b5ff7caa/AGENTS.md)).

## Adoption plan for Inari

### Do now

1. Pin `channel = "1.100.1"`. File: `rust-toolchain.toml`.
2. Add `rust-version = "1.91"` (iroh 1.6's floor) and the `[workspace.lints]` table;
   add `[lints] workspace = true` to each crate. Files: `Cargo.toml`, `crates/*/Cargo.toml`.
3. Set `[profile.dev] debug = "line-tables-only"` and
   `[profile.dev.package.insta] opt-level = 3`; remove release `incremental = true`.
   File: `Cargo.toml`.
4. Add `global-min-publish-age = "7 days"` and the Windows `+crt-static`, `/Brepro`, and
   `/PDBALTPATH` flags. File: `.cargo/config.toml`.
5. Add `disallowed-methods` for `std::env::set_var`,
   `tracing::subscriber::set_global_default`, and `chrono::Utc::now`. File: `clippy.toml`.
6. Add licenses, `[bans] deny = ["native-tls", "openssl"]`, and `allow-git` for the
   pinned `tower-sessions-stores` revision. File: `deny.toml`.
7. Add `cargo-nextest`, `cargo-deny`, `cargo-shear`, `cargo-insta`, `typos`, and `zizmor`,
   but no `[wrappers.cargo]` entry. File: `mise.toml`.
8. Make `just check` the one gate: `mbx nextest run`, `mbx test --doc`, `cargo deny check`,
   `cargo shear`, `typos`. File: `justfile`.
9. Set `CARGO_BUILD_WARNINGS: deny` and drop `-- -D warnings`; add zizmor and a
   `required-checks` job. Files: `.github/workflows/desktop.yaml`, new `.github/workflows/ci.yaml`.
10. Group weekly Cargo and Actions updates with `cooldown.default-days: 7`.
    File: `.github/dependabot.yml`.
11. Add project words. File: `_typos.toml`.

### Do with the Rust Agent

1. Write protocol, pairing, and job logic as sans-IO state machines; test them with
   `insta` and seeded simulations. Files: new Agent crates under `crates/`.
2. Add `default`, `ci` (JUnit), and `netsim` profiles, a `serial` group, and Linux
   patchbay tests in `netsim`. File: `.config/nextest.toml`.
3. One integration binary per crate with `autotests = false` and a forgotten-file guard.
   Files: `crates/*/Cargo.toml`, `crates/*/tests/`.
4. Replace `chrono` and `humantime-serde` with `jiff`. Files: `Cargo.toml`,
   `crates/inari-server`, `crates/inari-gateway`.
5. Add one `init` with a reloadable `EnvFilter`, quiet-crate defaults, and a
   `tracing-appender` file layer with `max_log_files`; copy firezone's level rules.
   Files: new `crates/inari-logging`, `clippy.toml`, `AGENTS.md`.
6. Move schema and CLI-reference generation into `xtask` with `Mode::{Write, Check}` and a
   check-mode test. Files: `xtask/`, `.cargo/config.toml`, `justfile`.
7. Build release binaries with `cargo auditable`; keep Syft. File:
   `.github/workflows/release.yaml`.
8. Add the Rust agent rules from [section 10](#10-agent-friendly-dx), and a `CLAUDE.md`
   that contains `@AGENTS.md`. Files: `AGENTS.md`, `CLAUDE.md`.
9. Check in `rust-analyzer.cargo.features = "all"` and Clippy on save.
   File: `.vscode/settings.json`.

### Later

1. SDK: `#![deny(missing_docs)]`, README doctest, `cargo semver-checks`, minimal versions.
   Files: SDK `src/lib.rs`, CI workflow.
2. PyO3 `abi3-py310` wheels through maturin; pin `wasm-bindgen-cli` to the crate version.
   Files: SDK `Cargo.toml`, `pyproject.toml`, `mise.toml`.
3. Windows `linker = "rust-lld"` after a clean MSIX build and signature check.
   File: `.cargo/config.toml`.
4. Rune headless snapshot tests for Device Center views.
   File: `crates/inari-device-center/tests/`.
5. nextest `rdeps()` path filtering when the workspace passes about 20 crates.
   File: CI workflow.
6. Re-evaluate `winapp` when it leaves preview and Cranelift when it ships on stable.

## Source revisions

| Repository | Commit | Date |
| --- | --- | --- |
| astral-sh/uv | `03d0f8f8fec3` | 2026-12-04 |
| astral-sh/ruff | `1c3067871d09` | 2026-12-06 |
| oxc-project/oxc | `9116f9dc008f` | 2026-12-06 |
| jdx/mise | `513abdb50314` | 2026-12-06 |
| rust-lang/rust-analyzer | `ab4c80c6aaef` | 2026-12-05 |
| zed-industries/zed | `344bcda06a42` | 2026-12-06 |
| jj-vcs/jj | `6012eecc6b5e` | 2026-12-05 |
| tokio-rs/tokio | `d64421a1fcd5` | 2026-12-02 |
| n0-computer/iroh | `a1947ee205ef` | 2026-12-04 |
| firezone/firezone | `f52a55df08ed` | 2026-12-06 |
| mullvad/mullvadvpn-app | `7290ea8735ae` | 2026-12-04 |
| biomejs/biome | `2782fe170d2b` | 2026-12-06 |
| helix-editor/helix | `ffcec2edeb99` | 2026-11-30 |
| anomalyco/rune | `a047e5711b0e` | 2026-12-07 |
| n0-computer/n0-error | `cab271852b8c` | 2026-12-04 |
| n0-computer/iroh-ffi | `66a8d619a4d7` | 2026-10-22 |
