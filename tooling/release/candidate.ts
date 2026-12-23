import type { PackageDraft, PackageGraph, TegamiPlugin } from "tegami";
import { createCli } from "tegami/cli";

import { createRelease } from "./release.ts";

/**
 * Adds `tegami candidate`, which versions the working tree for a signed test build.
 * It is `tegami version` without the pull request, and with an optional alpha sequence
 * so that Windows accepts the build as an upgrade of an installed candidate.
 */
export function candidateCommand(): TegamiPlugin {
  return {
    name: "inari:candidate",
    initCli(cli) {
      cli
        .command("candidate", { description: "version the working tree for a Windows test build" })
        .positional("sequence", false)
        .action(async ({ positionals: { sequence = "" } }) => {
          const candidate = createRelease({
            versionPr: false,
            plugins: [
              {
                name: "inari:candidate-version",
                initCliDraft(draft) {
                  configureWindowsCandidate(this.graph, draft.getPackageDrafts(), sequence);
                },
              },
            ],
          });
          await createCli(candidate).parseAsync(["version", "--no-checks"]);
        });
    },
  };
}

export function candidateVersion(
  version: string | undefined,
  sequence: string,
): string | undefined {
  if (!/^\d+$/.test(sequence) || Number(sequence) > 999) {
    throw new Error("The candidate sequence must be an integer from 0 through 999.");
  }
  const match = version?.match(/^(\d+\.\d+\.\d+)-alpha\.(\d+)$/);
  if (!match) return version;
  if (Number(sequence) < Number(match[2])) {
    throw new Error("The candidate sequence cannot precede the pending release version.");
  }
  return `${match[1]}-alpha.${Number(sequence)}`;
}

export function setCandidateSequence(draft: PackageDraft, sequence: string): void {
  const bumpVersion = draft.bumpVersion.bind(draft);
  draft.bumpVersion = (pkg) => candidateVersion(bumpVersion(pkg), sequence);
}

export function configureWindowsCandidate(
  graph: PackageGraph,
  drafts: ReadonlyMap<string, PackageDraft>,
  sequence: string,
): void {
  const id = "msix:inari-device-center";
  const pkg = graph.get(id);
  const pending = pkg && drafts.get(id)?.bumpVersion(pkg);
  if (!pkg?.version || !pending || pending === pkg.version) {
    throw new Error("A Windows candidate needs a pending Device Center version change.");
  }
  if (sequence) {
    for (const entry of drafts.values()) {
      setCandidateSequence(entry, sequence);
    }
  }
}
