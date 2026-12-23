import { pip } from "@tegami/pip";
import { tegami, type Tegami, type TegamiPlugin } from "tegami";
import { cargo } from "tegami/plugins/cargo";
import { github } from "tegami/plugins/github";

import { helm } from "./helm/index.ts";
import { msix } from "./msix/index.ts";

export interface ReleaseOptions {
  /** Set to `false` to version the working tree without opening the version pull request. */
  versionPr?: false;
  plugins?: TegamiPlugin[];
}

/**
 * The Python packages reach users inside the signed Windows bundle, never through PyPI.
 * Tegami keeps the first preflight it gets, so this plugin has to come before `pip()`.
 */
const bundledPython: TegamiPlugin = {
  name: "inari:bundled-python",
  publishPreflight({ pkg }) {
    if (pkg.manager === "pip") return { shouldPublish: false };
  },
};

export function createRelease({ versionPr, plugins = [] }: ReleaseOptions = {}): Tegami {
  return tegami({
    conventionalCommits: true,
    // The server crates ship as container images, and the npm workspace is tooling.
    // The Agent links the last three, so they have no release of their own.
    ignore: [
      /^npm:/,
      /^cargo:controller/,
      "cargo:inari-router",
      "cargo:contract",
      "cargo:key-registration",
      "cargo:sdk",
    ],
    groups: {
      edge: { prerelease: "alpha", syncBump: true, syncGitTag: true },
      "controller-chart": { syncGitTag: true },
    },
    packages: {
      "pip:inari": { group: "edge" },
      "pip:inari-brand": { group: "edge" },
      "pip:inari-print-contracts": { group: "edge" },
      "cargo:inari": { group: "edge" },
      "cargo:inari-agent-client": { group: "edge" },
      "cargo:inari-device-center": { group: "edge" },
      "msix:inari-device-center": { group: "edge" },
      "helm:inari": { group: "controller-chart" },
    },
    plugins: [
      bundledPython,
      pip(),
      cargo(),
      helm({
        chart: "deploy/helm/inari",
        registry: "ghcr.io",
        repository: "hadronomy/charts",
        certificateIdentity:
          "^https://github.com/hadronomy/inari/.github/workflows/release\\.yaml@refs/heads/main$",
        certificateIssuer: "https://token.actions.githubusercontent.com",
      }),
      github({ repo: "hadronomy/inari", versionPr }),
      msix({
        manifest: "deploy/windows/package.toml",
        bundles: "target/release/windows",
      }),
      ...plugins,
    ],
  });
}
