import { join } from "node:path";

import type { TegamiPlugin } from "tegami";

import { HelmChart } from "./chart.ts";
import { HelmPublishTask, type ChartRepository } from "./publish.ts";

export interface HelmPluginOptions extends ChartRepository {
  /** Chart directory, relative to the workspace root. */
  chart: string;
}

/** Versions a Helm chart, pushes it to an OCI registry, and signs it with keyless Cosign. */
export function helm({ chart: path, ...repository }: HelmPluginOptions): TegamiPlugin {
  let chart: HelmChart;

  return {
    name: "inari:helm",
    async resolve() {
      chart = await HelmChart.load(join(this.cwd, path));
      this.graph.add(chart);
    },
    async applyDraft(draft) {
      const version = draft.getPackageDraft(chart.id)?.bumpVersion(chart);
      if (version && version !== chart.version) await chart.writeVersion(version);
    },
    publishPreflight({ pkg }) {
      if (pkg === chart) return { shouldPublish: true };
    },
    publishTasks({ plan }) {
      return plan.getPackagesToPublish().includes(chart) && new HelmPublishTask(chart, repository);
    },
  };
}
