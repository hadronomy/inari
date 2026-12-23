import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import { WorkspacePackage } from "tegami";
import { parseDocument, type Document } from "yaml";
import { z } from "zod";

const manifestSchema = z.looseObject({
  apiVersion: z.literal("v2", { error: "Only Helm apiVersion v2 charts are supported." }),
  name: z
    .string()
    .regex(
      /^[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?$/,
      "A Helm chart name must be a lowercase DNS-compatible name.",
    ),
  version: z.string().trim().min(1, "A Helm chart must have a version."),
});

export class HelmChart extends WorkspacePackage {
  readonly manager = "helm";
  readonly name: string;
  readonly path: string;
  readonly #manifest: Document;
  #version: string;

  private constructor(path: string, manifest: Document) {
    super();
    const { name, version } = manifestSchema.parse(manifest.toJS());
    this.path = path;
    this.name = name;
    this.#manifest = manifest;
    this.#version = version;
  }

  get version(): string {
    return this.#version;
  }

  /** Writes only the version, so comments and key order survive. */
  async writeVersion(version: string): Promise<void> {
    this.#version = version;
    this.#manifest.set("version", version);
    await writeFile(manifestPath(this.path), this.#manifest.toString({ lineWidth: 0 }));
  }

  static async load(path: string): Promise<HelmChart> {
    const manifest = parseDocument(await readFile(manifestPath(path), "utf8"));
    const [error] = manifest.errors;
    if (error) throw new Error(`Invalid Helm manifest in ${path}: ${error.message}`);
    return new HelmChart(path, manifest);
  }
}

function manifestPath(chartPath: string): string {
  return join(chartPath, "Chart.yaml");
}
