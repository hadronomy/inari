import { Octokit } from "@octokit/rest";

import type { ReleaseAsset, ReleaseBundle } from "./bundle.ts";

export interface ReleaseAssetsOptions {
  /** GitHub repository as `owner/name`. */
  repo: string;
  tag: string;
  token?: string | undefined;
  fetch?: typeof fetch;
}

/** Octokit logs every failed request and then throws, and a missing release is a normal answer. */
const quiet = { debug() {}, info() {}, warn: console.warn, error() {} };

/** The files attached to one GitHub release. */
export class ReleaseAssets {
  readonly #octokit: Octokit;
  readonly #repository: { owner: string; repo: string };
  readonly #tag: string;

  constructor({ repo, tag, token, fetch }: ReleaseAssetsOptions) {
    const [owner, name] = repo.split("/");
    if (!owner || !name) throw new Error(`Expected a repository as owner/name, not "${repo}".`);
    this.#octokit = new Octokit({ auth: token, log: quiet, request: { fetch } });
    this.#repository = { owner, repo: name };
    this.#tag = tag;
  }

  async include(names: readonly string[]): Promise<boolean> {
    const release = await this.#findRelease();
    if (!release) return false;
    const assets = await this.#list(release.id);
    const uploaded = new Set(
      assets.filter((asset) => asset.state === "uploaded").map((asset) => asset.name),
    );
    return names.every((name) => uploaded.has(name));
  }

  /**
   * Replaces whatever an interrupted upload left behind.
   *
   * The checksums go up last and come down first. Their presence therefore means that the rest
   * of the release is one complete bundle, and never a mix of two builds.
   */
  async upload({ payload, checksums }: ReleaseBundle): Promise<void> {
    const release = await this.#findRelease();
    if (!release) throw new Error(`GitHub release ${this.#tag} does not exist.`);

    const existing = new Map(
      (await this.#list(release.id)).map((asset) => [asset.name, asset] as const),
    );
    const stale = existing.get(checksums.name);
    if (stale) await this.#delete(stale.id);

    await Promise.all(
      payload.map(async (asset) => {
        const published = existing.get(asset.name);
        if (published?.state === "uploaded" && published.digest === asset.digest) return;
        if (published) await this.#delete(published.id);
        await this.#upload(release.id, asset);
      }),
    );
    await this.#upload(release.id, checksums);
  }

  async #findRelease(): Promise<{ id: number } | undefined> {
    try {
      const { data } = await this.#octokit.rest.repos.getReleaseByTag({
        ...this.#repository,
        tag: this.#tag,
      });
      return data;
    } catch (error) {
      if (error instanceof Error && "status" in error && error.status === 404) return undefined;
      throw error;
    }
  }

  #list(releaseId: number) {
    return this.#octokit.paginate(this.#octokit.rest.repos.listReleaseAssets, {
      ...this.#repository,
      release_id: releaseId,
      per_page: 100,
    });
  }

  async #delete(assetId: number): Promise<void> {
    await this.#octokit.rest.repos.deleteReleaseAsset({ ...this.#repository, asset_id: assetId });
  }

  async #upload(releaseId: number, { name, data }: ReleaseAsset): Promise<void> {
    await this.#octokit.rest.repos.uploadReleaseAsset({
      ...this.#repository,
      release_id: releaseId,
      name,
      // Octokit sends binary bodies as they are, but its generated type only allows a string.
      data: data as unknown as string,
      headers: { "content-type": "application/octet-stream" },
    });
  }
}
