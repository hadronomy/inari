import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { PackagePublishTask, type PackagePublishTaskResult } from "tegami";

import { packageChart } from "./archive.ts";
import type { HelmChart } from "./chart.ts";
import { run, succeeds } from "./process.ts";
import { resolveOciArtifact, type OciArtifact } from "./registry.ts";

export interface ChartRepository {
  registry: string;
  /** Path under the registry that holds the charts. */
  repository: string;
  /** Regular expression for the workflow identity that may sign a chart. */
  certificateIdentity: string;
  certificateIssuer: string;
}

/** A chart is published once its tag exists and carries a signature from the release workflow. */
export class HelmPublishTask extends PackagePublishTask<HelmChart> {
  readonly #target: ChartRepository;

  constructor(chart: HelmChart, target: ChartRepository) {
    super(chart);
    this.#target = target;
  }

  override async status(): Promise<"done" | "pending"> {
    const artifact = await this.#resolve();
    return artifact && (await this.#isSigned(artifact)) ? "done" : "pending";
  }

  override async publish(): Promise<PackagePublishTaskResult> {
    const published = await this.#resolve();
    if (published && (await this.#isSigned(published))) return { type: "skipped" };

    const artifact = await this.#push(published);
    await run("cosign", ["sign", "--yes", this.#immutableReference(artifact)]);
    if (!(await this.#isSigned(artifact))) {
      throw new Error(`The signature on ${this.pkg.name}@${this.pkg.version} did not verify.`);
    }
    return { type: "published" };
  }

  /** Never signs a chart that this source did not produce, even when the tag already exists. */
  async #push(published: OciArtifact | undefined): Promise<OciArtifact> {
    const workspace = await mkdtemp(join(tmpdir(), "inari-helm-"));
    try {
      const archive = await packageChart(this.pkg, workspace);
      if (!published) {
        const { registry, repository } = this.#target;
        await run("helm", ["push", archive.path, `oci://${registry}/${repository}`]);
      }
      const artifact = published ?? (await this.#resolve());
      if (artifact?.chartLayerDigest !== archive.digest) {
        throw new Error(
          `The registry holds a different chart for ${this.pkg.name}@${this.pkg.version}.`,
        );
      }
      return artifact;
    } finally {
      await rm(workspace, { force: true, recursive: true });
    }
  }

  #resolve(): Promise<OciArtifact | undefined> {
    return resolveOciArtifact({
      registry: this.#target.registry,
      repository: `${this.#target.repository}/${this.pkg.name}`,
      tag: this.pkg.version,
    });
  }

  #isSigned(artifact: OciArtifact): Promise<boolean> {
    return succeeds("cosign", [
      "verify",
      "--timeout",
      "20s",
      "--certificate-identity-regexp",
      this.#target.certificateIdentity,
      "--certificate-oidc-issuer",
      this.#target.certificateIssuer,
      this.#immutableReference(artifact),
    ]);
  }

  #immutableReference({ digest }: OciArtifact): string {
    const { registry, repository } = this.#target;
    return `${registry}/${repository}/${this.pkg.name}@${digest}`;
  }
}
