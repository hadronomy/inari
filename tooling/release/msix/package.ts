import { readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";

import initToml, { edit, parse } from "@rainbowatcher/toml-edit-js";
import { WorkspacePackage } from "tegami";
import { z } from "zod";

import { toMsixVersion } from "./version.ts";

const manifestSchema = z.looseObject({
  package: z.looseObject({
    name: z.string().trim().min(1),
    version: z.string().trim().min(1),
    msix_version: z.string().regex(/^\d{1,5}(?:\.\d{1,5}){3}$/),
    identity_name: z.string().trim().min(1),
    publisher: z.string().trim().min(1),
    display_name: z.string().trim().min(1),
    publisher_display_name: z.string().trim().min(1),
    service_name: z.string().trim().min(1),
    minimum_windows_version: z.string().regex(/^\d+(?:\.\d+){3}$/),
    architecture: z.literal("x64", { error: "Only Windows x64 MSIX packages are supported." }),
  }),
});

export class MsixPackage extends WorkspacePackage {
  readonly manager = "msix";
  readonly name: string;
  readonly path: string;
  readonly #manifestPath: string;
  #manifest: string;
  #version: string;

  private constructor(manifestPath: string, manifest: string) {
    super();
    const { name, version } = manifestSchema.parse(parse(manifest)).package;
    this.path = dirname(manifestPath);
    this.name = name;
    this.#manifestPath = manifestPath;
    this.#manifest = manifest;
    this.#version = version;
  }

  get version(): string {
    return this.#version;
  }

  /** Writes the semantic version and the four-part version that Windows compares. */
  async writeVersion(version: string): Promise<void> {
    this.#version = version;
    this.#manifest = edit(this.#manifest, "package.version", version);
    this.#manifest = edit(this.#manifest, "package.msix_version", toMsixVersion(version));
    await writeFile(this.#manifestPath, `${this.#manifest.trimEnd()}\n`);
  }

  static async load(manifestPath: string): Promise<MsixPackage> {
    await initToml();
    return new MsixPackage(manifestPath, await readFile(manifestPath, "utf8"));
  }
}
