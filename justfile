set windows-shell := ["powershell", "-NoLogo", "-NoProfile", "-Command"]

# Cargo fails on any compiler or Clippy warning without changing build
# fingerprints, so the gate reuses what an ordinary build already compiled.
export CARGO_BUILD_WARNINGS := "deny"

# Show the available repository workflows.
default:
    @just --list --unsorted

# Sync every workspace package into the current environment.
sync:
    uv sync --all-packages
    bun install --frozen-lockfile

# Format every language surface.
format:
    mbx fmt --all
    uv run --no-sync --group dev ruff format packages/agent deploy/windows deploy/odoo
    bun run format

# Lint the Python packages with Ruff and every Rust target with Clippy.
lint:
    mbx clippy --workspace --all-targets --all-features
    mbx clippy -p controller-web --no-default-features --features ssr
    uv run --no-sync --group dev ruff check packages/agent deploy/windows deploy/odoo
    bun run lint

# Validate the hydration crate for the browser target.
lint-wasm:
    mbx clippy -p controller-hydrate --target wasm32-unknown-unknown

# Type check the Python packages with ty.
typecheck:
    uvx ty check
    bun run typecheck

# Validate and build the Tegami release packages.
check-release:
    bun run format:check
    bun run lint
    bun run typecheck
    bun test tooling
    node --import ./packages/odoo-inari/tests/register_odoo_loader.mjs --test packages/odoo-inari/tests/*.test.mjs
    bun run build:release
    bash deploy/odoo/check_artifact.sh

# Lint the maintained Markdown documentation.
check-docs:
    bun run docs:check

# Regenerate and verify the local-agent contract consumed by the Rust client.
check-contracts:
    uv run --directory packages/agent python -m inari.local_api.openapi ../../contracts/local-agent.openapi.json ../../contracts/local-agent.codegen.openapi.json
    git diff --exit-code -- contracts/local-agent.openapi.json contracts/local-agent.codegen.openapi.json

# Show the release changes Tegami would version without writing them.
release-preview:
    bun run release:preview

# Build and sign Inari Device Center on a Windows release host.
build-windows:
    powershell -NoLogo -NoProfile -File deploy/windows/build.ps1

# Build the server binary and hydrated WASM/CSS bundle.
build-web:
    mbx leptos build --release

# Lint, render, schema-check, and package the Kubernetes distribution.
check-kubernetes:
    scripts/validate-kubernetes.sh

# Validate rendered manifests through a real Kubernetes API server in kind.
check-kubernetes-server:
    scripts/validate-kubernetes-server.sh

# Check spelling, dependency policy, unused dependencies and workflows.
check-hygiene:
    typos
    cargo-deny --locked check
    cargo-shear
    zizmor --offline .github/workflows

# Run the Rust tests and doctests.
test-rust:
    mbx nextest run --workspace --no-tests=warn
    mbx test --workspace --doc

# Run the repository verification suite.
check: lint lint-wasm typecheck check-release check-docs check-contracts check-hygiene
    mbx fmt --all --check
    just test-rust
    uv run --no-sync --group dev python -m pytest deploy/windows/tests -q
    uv run --directory packages/agent --group dev pytest tests -q
    just check-kubernetes
