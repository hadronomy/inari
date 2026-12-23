import { afterEach, beforeEach, expect, spyOn, test, type Mock } from "bun:test";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { tegami, type PublishOptions } from "tegami";
import { github as githubPlugin } from "tegami/plugins/github";

import { CHECKSUMS, payloadNames } from "./bundle.ts";
import { FakeGitHub } from "./github.fixture.ts";
import { msix } from "./index.ts";

const MANIFEST = `# kept
[package]
name = "inari-device-center"
version = "1.20.0-alpha.1"
msix_version = "1.20.0.1001"
identity_name = "Hadronomy.Inari"
publisher = "CN=Hadronomy"
display_name = "Inari"
publisher_display_name = "Hadronomy"
service_name = "InariAgent"
minimum_windows_version = "10.0.19041.0"
architecture = "x64"
`;
const VERSION = "1.20.0-alpha.2";
const PAYLOAD = payloadNames(VERSION);
const INSTALLER = PAYLOAD[1]!;

let workspace: string;
let github: FakeGitHub;
let fetchMock: Mock<typeof fetch>;

beforeEach(async () => {
  workspace = await mkdtemp(join(tmpdir(), "inari-msix-"));
  await mkdir(join(workspace, ".tegami"));
  await writeFile(join(workspace, "package.toml"), MANIFEST);
  await writeFile(
    join(workspace, ".tegami", "change.md"),
    '---\npackages:\n  "msix:inari-device-center": patch\n---\n\n### Change\n',
  );
  github = new FakeGitHub();
  fetchMock = spyOn(globalThis, "fetch").mockImplementation(github.fetch);

  await (await createRelease().draft()).apply();
  await writeBundle();
});

afterEach(async () => {
  fetchMock.mockRestore();
  await rm(workspace, { recursive: true });
});

test("versions the package for people and for Windows", async () => {
  expect(await readFile(join(workspace, "package.toml"), "utf8")).toBe(
    MANIFEST.replace("alpha.1", "alpha.2").replace("1.20.0.1001", "1.20.0.1002"),
  );
});

test("attaches the bundle after Tegami creates the release", async () => {
  await publish();

  expect(github.writes[0]).toBe("create release");
  expect(github.writes.slice(1, -1).toSorted()).toEqual(
    PAYLOAD.map((name) => `upload ${name}`).toSorted(),
  );
  expect(github.writes.at(-1)).toBe(`upload ${CHECKSUMS}`);
});

test("finishes an interrupted upload without a second release", async () => {
  github.failUpload = INSTALLER;
  await expect(publish()).rejects.toThrow("Upload interrupted");
  expect(await status()).toBe("pending");

  github.failUpload = undefined;
  github.writes.length = 0;
  await publish();

  expect(github.writes).toEqual([`upload ${INSTALLER}`, `upload ${CHECKSUMS}`]);
  expect(await status()).toBe("success");
});

test("does not need a local bundle once the release is complete", async () => {
  await publish();
  await rm(join(workspace, "bundles"), { recursive: true });

  expect(await publish()).toBe("skipped");
});

test("creates no release for a bundle that does not match its checksums", async () => {
  await writeFile(join(workspace, "bundles", VERSION, INSTALLER), "tampered");

  await expect(publish()).rejects.toThrow(`${CHECKSUMS} does not match ${INSTALLER}`);
  expect(github.writes).toEqual([]);
});

test("changes nothing in a dry run", async () => {
  await publish({ dryRun: true });

  expect(github.writes).toEqual([]);
});

function createRelease() {
  return tegami({
    cwd: workspace,
    packages: { "msix:inari-device-center": { prerelease: "alpha" } },
    plugins: [
      githubPlugin({ repo: "hadronomy/inari", token: "test", createTags: false }),
      msix({ manifest: "package.toml", bundles: "bundles" }),
    ],
  });
}

function publish(options?: PublishOptions) {
  return createRelease().publish(options);
}

async function status() {
  return (await createRelease().getPublishStatus()).status;
}

async function writeBundle(): Promise<void> {
  const directory = join(workspace, "bundles", VERSION);
  await mkdir(directory, { recursive: true });
  const lines = await Promise.all(
    PAYLOAD.map(async (name) => {
      await writeFile(join(directory, name), name);
      return `${createHash("sha256").update(name).digest("hex")}  ${name}\r\n`;
    }),
  );
  await writeFile(join(directory, CHECKSUMS), lines.join(""));
}
