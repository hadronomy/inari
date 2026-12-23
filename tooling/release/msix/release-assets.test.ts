import { beforeEach, expect, test } from "bun:test";
import { createHash } from "node:crypto";

import type { ReleaseAsset, ReleaseBundle } from "./bundle.ts";
import { FakeGitHub } from "./github.fixture.ts";
import { ReleaseAssets } from "./release-assets.ts";

const bundle: ReleaseBundle = {
  payload: [asset("Device-Center.exe"), asset("Device-Center.msix")],
  checksums: asset("SHA256SUMS"),
};
const names = [...bundle.payload, bundle.checksums].map(({ name }) => name);

let github: FakeGitHub;
let assets: ReleaseAssets;

beforeEach(() => {
  github = new FakeGitHub();
  github.release = { id: 42 };
  assets = new ReleaseAssets({ repo: "hadronomy/inari", tag: "edge@1.0.0", fetch: github.fetch });
});

test("uploads the checksums after the files they describe", async () => {
  await assets.upload(bundle);

  expect(github.writes.at(-1)).toBe("upload SHA256SUMS");
  expect(github.writes).toHaveLength(3);
  expect(await assets.include(names)).toBe(true);
});

test("withdraws the checksums before it replaces a file, and keeps matching files", async () => {
  github.add("Device-Center.exe");
  github.add("Device-Center.msix", "an older build");
  github.add("SHA256SUMS");

  await assets.upload(bundle);

  expect(github.writes).toEqual([
    "delete SHA256SUMS",
    "delete Device-Center.msix",
    "upload Device-Center.msix",
    "upload SHA256SUMS",
  ]);
});

test("replaces a file whose upload was cut off", async () => {
  github.add("Device-Center.exe", "Device-Center.exe", "starter");

  await assets.upload(bundle);

  expect(github.writes).toContain("delete Device-Center.exe");
  expect(github.writes).toContain("upload Device-Center.exe");
});

test("is incomplete while a file is missing or still uploading", async () => {
  github.add("Device-Center.exe");
  github.add("SHA256SUMS");
  expect(await assets.include(names)).toBe(false);

  github.add("Device-Center.msix", "Device-Center.msix", "starter");
  expect(await assets.include(names)).toBe(false);
});

test("treats a missing release as incomplete and refuses to upload to it", async () => {
  github.release = undefined;

  expect(await assets.include(names)).toBe(false);
  await expect(assets.upload(bundle)).rejects.toThrow("edge@1.0.0 does not exist");
});

test("reports an API failure instead of a missing release", async () => {
  github.outage = true;

  await expect(assets.include(names)).rejects.toThrow("Unavailable");
});

function asset(name: string): ReleaseAsset {
  const digest = `sha256:${createHash("sha256").update(name).digest("hex")}`;
  return { name, data: Buffer.from(name), digest };
}
