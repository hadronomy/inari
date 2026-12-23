import { afterEach, expect, test } from "bun:test";
import { mkdir, mkdtemp, readFile, rm, utimes, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { packageChart } from "./archive.ts";
import { HelmChart } from "./chart.ts";

const MANIFEST =
  "# kept\napiVersion: v2\nname: inari\ndescription: Production deployment for the Inari private device controller and Zenoh data plane\nversion: 0.2.0\n";

const workspaces: string[] = [];

afterEach(async () => {
  await Promise.all(workspaces.splice(0).map((path) => rm(path, { recursive: true })));
});

test("updates only the chart version while preserving comments and order", async () => {
  const directory = await writeChart();

  await (await HelmChart.load(directory)).writeVersion("0.3.0");

  expect(await readFile(join(directory, "Chart.yaml"), "utf8")).toBe(
    MANIFEST.replace("0.2.0", "0.3.0"),
  );
});

test("packages two checkouts of the same chart into the same archive", async () => {
  const first = await writeChart("2026-07-13T00:00:00Z");
  const second = await writeChart("2026-07-14T00:00:00Z");

  expect(await archiveDigest(first)).toBe(await archiveDigest(second));
});

test("gives a changed chart another digest", async () => {
  const chart = await writeChart();
  const original = await archiveDigest(chart);
  await writeFile(join(chart, "templates", "service.yaml"), "kind: Secret\n");

  expect(await archiveDigest(chart)).not.toBe(original);
});

async function workspace(): Promise<string> {
  const path = await mkdtemp(join(tmpdir(), "inari-helm-"));
  workspaces.push(path);
  return path;
}

async function writeChart(modified = "2026-07-13T00:00:00Z"): Promise<string> {
  const directory = join(await workspace(), "chart");
  await mkdir(join(directory, "templates"), { recursive: true });
  await writeFile(join(directory, "Chart.yaml"), MANIFEST);
  await writeFile(join(directory, "templates", "service.yaml"), "kind: Service\n");
  const time = new Date(modified);
  await Promise.all(
    ["Chart.yaml", "templates/service.yaml"].map((file) =>
      utimes(join(directory, file), time, time),
    ),
  );
  return directory;
}

async function archiveDigest(directory: string): Promise<string> {
  return (await packageChart(await HelmChart.load(directory), await workspace())).digest;
}
