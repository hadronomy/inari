import { createHash } from "node:crypto";
import { cp, readFile, readdir, utimes } from "node:fs/promises";
import { basename, join } from "node:path";

import type { HelmChart } from "./chart.ts";
import { run } from "./process.ts";

export interface ChartArchive {
  path: string;
  /** Equals the digest of the chart layer once this archive is in an OCI registry. */
  digest: string;
}

/**
 * Packages a chart so that the same files always give the same archive.
 *
 * Helm copies file times into the archive, and every checkout has new ones. Fixed times let a
 * retry prove, from the digest alone, that the chart in the registry is the one it would push.
 */
export async function packageChart(chart: HelmChart, workspace: string): Promise<ChartArchive> {
  const source = join(workspace, "source", basename(chart.path));
  await cp(chart.path, source, { recursive: true });
  const files = await readdir(source, { recursive: true });
  await Promise.all(files.map((file) => utimes(join(source, file), 0, 0)));

  await run("helm", ["package", source, "--destination", workspace]);
  const path = join(workspace, `${chart.name}-${chart.version}.tgz`);
  const digest = createHash("sha256")
    .update(await readFile(path))
    .digest("hex");
  return { path, digest: `sha256:${digest}` };
}
