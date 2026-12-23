# Releasing Inari

Inari uses [Tegami](https://tegami.fuma-nama.dev) to turn reviewed changelog
entries into versioned, recoverable releases. Bun installs the release tools, and
the Node.js version pinned in `mise.toml` runs their TypeScript without a build.

## Release groups

There are two release lines:

| Group | Ships | Versioning |
| --- | --- | --- |
| `edge` | Agent, Device Center, brand and print-contract packages, and Windows MSIX | One synchronized version and tag |
| `controller-chart` | Helm chart | Independent version and tag |

The Python packages are private release inputs. The Rust desktop crates are
versioned with the edge group but are not published to crates.io; the signed
Device Center executable ships with the GitHub release and inside the MSIX.

[`tooling/release/release.ts`](../tooling/release/release.ts) defines the groups.
A test fails when a new crate or Python package has no group and is not ignored.

## Add a release note to the pull request

Every user-visible or operational change needs a pending Markdown file under
`.tegami/`. The easiest way to create one is the interactive prompt:

```sh
mise exec -- bun run tegami
```

Choose `group:edge` for changes that ship in the agent, tray, brand assets, or
MSIX. Choose `group:controller-chart` for chart-only changes. Write the note for
the person receiving the release: say what changed and why they will notice,
without narrating the implementation history.

Preview the version plan before opening the pull request:

```sh
mise exec -- bun run tegami plan
```

Do not edit `.tegami/publish-lock.yaml` or package `CHANGELOG.md` files by hand.

## Version and publish

Each run of the release workflow asks `tegami plan` for the next step:

- **Version**: a change is pending. The workflow opens or updates the **Version
  Packages** pull request, which consumes the notes, updates versions and
  changelogs, and records the exact publish plan in a lock file.
- **Publish**: that pull request merged. The workflow publishes each release group
  that the plan names, and builds the Windows bundle only when `edge` is one of them.
- **None**: every group in the lock is already published.

Every publish task first checks the remote state and skips work that is already
done. When a publish fails, leave the lock in place, fix the cause, and rerun the
workflow. It resumes the missing work without duplicate tags, releases, or assets.
The next version replaces the finished lock.

Useful local commands:

```sh
mise exec -- just check-release
mise exec -- bun run tegami plan
mise exec -- bun run tegami publish --dry-run
mise exec -- bun run tegami --help
```

Pull-request previews run without write credentials. A separate trusted
workflow posts the rendered plan back to the pull request.

## Helm releases

The Helm plugin packages `deploy/helm/inari`, pushes it to
`oci://ghcr.io/hadronomy/charts`, and signs the immutable OCI digest with
keyless Cosign. The archive is reproducible, so a retry signs a chart that is
already in the registry only when its digest matches the local source. Kubernetes linting, schema checks, Kustomize rendering,
Kubeconform, KubeLinter, and the kind exercise run before publication and remain
independent from the registry push.

Cosign uses the GitHub Actions OIDC identity of the release workflow. There is
no long-lived signing key to provision. Verification binds the signature to the
repository, workflow file, branch, and public transparency-log entry.

## Windows releases

The protected Windows job builds one MSIX containing Device Center and the
agent service. It signs the Inari executables and package, validates the signing
chain with Windows machine stores, writes SHA-256 checksums, produces an SPDX
SBOM, and asks GitHub to attest the MSIX provenance.

The MSIX plugin verifies the bundle before Tegami creates a tag, then attaches the
files to the GitHub release. `SHA256SUMS` goes up last, so its presence means that
the release holds one complete bundle.

To test a signed build before a release, start the **Release** workflow on a branch
with `windows_candidate`. It versions the working tree with `tegami candidate` and
publishes nothing. Set `windows_candidate_sequence` to a higher alpha number when
the build must upgrade an installed candidate.

Windows signing depends on the `windows-release` environment secrets described
in [the signing runbook](windows-code-signing.md). Certificate trust and
installation steps for operators live in [the Windows guide](windows.md).

## Updating release dependencies

Tegami and `@tegami/pip` are exact-pinned because the Helm and MSIX plugins build on
its publish tasks. Read the upstream changelog before an update, refresh `bun.lock`,
and run `just check-release`. The MSIX tests publish through Tegami itself, and they
cover an interrupted upload and its retry.
