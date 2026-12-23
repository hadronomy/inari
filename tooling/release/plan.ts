import { appendFile } from "node:fs/promises";

import type { PackageGraph, Tegami, TegamiPlugin } from "tegami";

export interface VersionChange {
  id: string;
  from: string | undefined;
  to: string;
}

/** The one thing the release workflow does next. */
export type ReleasePlan =
  | { action: "version"; changes: VersionChange[] }
  | { action: "publish"; groups: string[] }
  | { action: "none" };

/** Adds `tegami plan`, which also writes step outputs when it runs in GitHub Actions. */
export function planCommand(release: () => Tegami): TegamiPlugin {
  return {
    name: "inari:plan",
    initCli(cli) {
      cli
        .command("plan", { description: "show whether the next step is to version or to publish" })
        .action(async ({ context }) => {
          const plan = await resolvePlan(release(), context.graph);
          console.log(describePlan(plan));
          const outputs = process.env.GITHUB_OUTPUT;
          if (outputs) await appendFile(outputs, stepOutputs(plan));
        });
    },
  };
}

/**
 * Pending changes win over an unfinished publish. Its lock describes an older commit, so
 * publishing it now would ship code that its release notes do not mention.
 */
export async function resolvePlan(
  release: Pick<Tegami, "draft" | "getPublishStatus">,
  graph: PackageGraph,
): Promise<ReleasePlan> {
  const draft = await release.draft();
  if (draft.hasPending()) {
    const changes = graph.getPackages().flatMap((pkg): VersionChange[] => {
      const to = draft.getPackageDraft(pkg.id)?.bumpVersion(pkg);
      return to && to !== pkg.version ? [{ id: pkg.id, from: pkg.version, to }] : [];
    });
    return { action: "version", changes };
  }

  const groups = await Promise.all(
    graph.getGroups().map(async ({ name }) => {
      const { status } = await release.getPublishStatus({ packages: [`group:${name}`] });
      return status === "pending" ? [name] : [];
    }),
  );
  const pending = groups.flat();
  return pending.length > 0 ? { action: "publish", groups: pending } : { action: "none" };
}

export function describePlan(plan: ReleasePlan): string {
  switch (plan.action) {
    case "version":
      return [
        "Next: version these packages.",
        ...plan.changes.map(({ id, from, to }) => `  ${id} ${from ?? "unversioned"} → ${to}`),
      ].join("\n");
    case "publish":
      return ["Next: publish these groups.", ...plan.groups.map((name) => `  ${name}`)].join("\n");
    case "none":
      return "Nothing to version or publish.";
  }
}

export function stepOutputs(plan: ReleasePlan): string {
  const groups = plan.action === "publish" ? plan.groups : [];
  return `action=${plan.action}\ngroups=${JSON.stringify(groups)}\n`;
}
