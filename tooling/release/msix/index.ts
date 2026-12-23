import { join } from "node:path";

import type { TegamiPlugin } from "tegami";

import { MsixPackage } from "./package.ts";
import { MsixPublishTask, MsixUploadTask } from "./publish.ts";
import { ReleaseAssets } from "./release-assets.ts";

export interface MsixPluginOptions {
  /** Package manifest, relative to the workspace root. */
  manifest: string;
  /** Directory with one signed bundle per version, relative to the workspace root. */
  bundles: string;
}

/** Versions the Windows package and attaches its signed bundle to the GitHub release. */
export function msix({ manifest, bundles }: MsixPluginOptions): TegamiPlugin {
  let msixPackage: MsixPackage;

  return {
    name: "inari:msix",
    async resolve() {
      msixPackage = await MsixPackage.load(join(this.cwd, manifest));
      this.graph.add(msixPackage);
    },
    async applyDraft(draft) {
      const version = draft.getPackageDraft(msixPackage.id)?.bumpVersion(msixPackage);
      if (version && version !== msixPackage.version) await msixPackage.writeVersion(version);
    },
    publishPreflight({ pkg }) {
      if (pkg === msixPackage) return { shouldPublish: true };
    },
    publishTasks({ plan }) {
      if (!plan.getPackagesToPublish().includes(msixPackage)) return;

      const { repo, token } = this.github ?? {};
      const tag = plan.packages.get(msixPackage.id)?.git?.tag;
      if (!repo || !tag) throw new Error("The MSIX plugin needs Tegami's GitHub plugin.");

      const publication = new MsixPublishTask(msixPackage, {
        assets: new ReleaseAssets({ repo, tag, token }),
        directory: join(this.cwd, bundles, msixPackage.version),
      });
      return [publication, new MsixUploadTask(publication)];
    },
  };
}
