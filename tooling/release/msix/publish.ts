import {
  PackagePublishTask,
  PublishTask,
  type PackagePublishTaskResult,
  type PublishTaskContext,
  type PublishTaskRunContext,
} from "tegami";

import { CHECKSUMS, loadReleaseBundle, payloadNames, type ReleaseBundle } from "./bundle.ts";
import type { MsixPackage } from "./package.ts";
import type { ReleaseAssets } from "./release-assets.ts";

export interface MsixPublication {
  assets: ReleaseAssets;
  /** Directory with the signed bundle for this version. */
  directory: string;
}

/**
 * Verifies the signed bundle before Tegami creates a tag or a release for it.
 * {@link MsixUploadTask} attaches the bundle afterwards, when the release exists.
 */
export class MsixPublishTask extends PackagePublishTask<MsixPackage> {
  readonly assets: ReleaseAssets;
  /** The verified bundle, or nothing when the release already has it. */
  bundle: ReleaseBundle | undefined;
  readonly #directory: string;

  constructor(pkg: MsixPackage, { assets, directory }: MsixPublication) {
    super(pkg);
    this.assets = assets;
    this.#directory = directory;
  }

  override async status(): Promise<"done" | "pending"> {
    const names = [...payloadNames(this.pkg.version), CHECKSUMS];
    return (await this.assets.include(names)) ? "done" : "pending";
  }

  override async publish(): Promise<PackagePublishTaskResult> {
    if ((await this.status()) === "done") return { type: "skipped" };
    this.bundle = await loadReleaseBundle(this.#directory, this.pkg.version);
    return { type: "published" };
  }
}

export class MsixUploadTask extends PublishTask<void> {
  readonly name: string;
  override readonly description = "Attach the signed Windows bundle to the GitHub release.";
  readonly #publication: MsixPublishTask;

  constructor(publication: MsixPublishTask) {
    super();
    this.name = `upload:${publication.pkg.id}`;
    this.#publication = publication;
  }

  /** The GitHub release task has no public type, so this waits for all of the other work. */
  override link({ plan }: PublishTaskContext): void {
    this.optionalWait.push(...plan.tasks.filter((task) => task !== this));
  }

  override async run({ plan }: PublishTaskRunContext): Promise<void> {
    if (plan.options.dryRun) return;
    // Tegami creates no release after a failure, and it reports that failure itself.
    if (this.optionalWait.some((task) => task.getResult()?.status === "failed")) return;

    const { assets, bundle } = this.#publication;
    if (bundle) await assets.upload(bundle);
  }
}
