import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

export interface ReleaseAsset {
  name: string;
  data: Buffer;
  digest: string;
}

export interface ReleaseBundle {
  payload: ReleaseAsset[];
  checksums: ReleaseAsset;
}

export const CHECKSUMS = "SHA256SUMS";

export function payloadNames(version: string): string[] {
  const base = `Inari-Device-Center_${version}_x64`;
  return [
    `${base}.exe`,
    `${base}.msix`,
    `${base}.spdx.json`,
    "hadronomy-code-signing-root.cer",
    "hadronomy-code-signing-root-fingerprint.txt",
    "inari-code-signing-issuer.cer",
    "inari-code-signing-issuer-fingerprint.txt",
  ];
}

/** Reads a signed bundle and refuses it when a file does not match the checksums it was built with. */
export async function loadReleaseBundle(
  directory: string,
  version: string,
): Promise<ReleaseBundle> {
  const [checksums, ...payload] = await Promise.all([
    loadAsset(directory, CHECKSUMS),
    ...payloadNames(version).map((name) => loadAsset(directory, name)),
  ]);
  const expected = parseChecksums(checksums.data.toString("utf8"));
  for (const { name, digest } of payload) {
    if (expected.get(name) !== digest) throw new Error(`${CHECKSUMS} does not match ${name}.`);
  }
  return { payload, checksums };
}

export function parseChecksums(source: string): Map<string, string> {
  const entries = new Map<string, string>();
  for (const line of source.split(/\r?\n/)) {
    if (!line.trim()) continue;
    const match = /^([a-f0-9]{64})  ([^/]+)$/.exec(line);
    if (!match) throw new Error(`${CHECKSUMS} contains an invalid entry.`);
    entries.set(match[2]!, `sha256:${match[1]}`);
  }
  return entries;
}

async function loadAsset(directory: string, name: string): Promise<ReleaseAsset> {
  const data = await readFile(join(directory, name));
  return { name, data, digest: `sha256:${createHash("sha256").update(data).digest("hex")}` };
}
