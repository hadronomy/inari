import { createHash } from "node:crypto";

interface Asset {
  id: number;
  name: string;
  state: "uploaded" | "starter";
  digest: string;
}

/** The part of GitHub's release API that a publish uses, held in memory. */
export class FakeGitHub {
  release: { id: number } | undefined;
  assets: Asset[] = [];
  /** Every change made to the release, in order. */
  readonly writes: string[] = [];
  /** Name of a file whose upload fails. */
  failUpload: string | undefined;
  /** Whether every request fails, as in a GitHub incident. */
  outage = false;
  #nextId = 1;

  readonly fetch: typeof fetch = Object.assign(
    async (...args: Parameters<typeof fetch>) => this.#respond(new Request(...args)),
    { preconnect: fetch.preconnect },
  );

  add(name: string, contents = name, state: Asset["state"] = "uploaded"): void {
    const digest = `sha256:${createHash("sha256").update(contents).digest("hex")}`;
    this.assets.push({ id: this.#nextId++, name, state, digest });
  }

  async #respond(request: Request): Promise<Response> {
    if (this.outage) return Response.json({ message: "Unavailable" }, { status: 503 });

    const { hostname, pathname, searchParams } = new URL(request.url);
    const path = decodeURIComponent(pathname).replace("/repos/hadronomy/inari", "");

    if (path.startsWith("/releases/tags/")) {
      return this.release ? Response.json(this.release) : notFound();
    }
    if (request.method === "POST" && path === "/releases") {
      this.release = { id: 42 };
      this.writes.push("create release");
      return Response.json(this.release, { status: 201 });
    }
    if (request.method === "GET" && path === "/releases/42/assets") {
      return Response.json(this.assets);
    }
    if (request.method === "POST" && hostname === "uploads.github.com") {
      const name = searchParams.get("name")!;
      if (name === this.failUpload) {
        return Response.json({ message: "Upload interrupted" }, { status: 502 });
      }
      this.add(name, await request.text());
      this.writes.push(`upload ${name}`);
      return Response.json({}, { status: 201 });
    }
    if (request.method === "DELETE") {
      const index = this.assets.findIndex(({ id }) => path === `/releases/assets/${id}`);
      const [removed] = this.assets.splice(index, 1);
      this.writes.push(`delete ${removed!.name}`);
      return new Response(null, { status: 204 });
    }
    return notFound();
  }
}

function notFound(): Response {
  return Response.json({ message: "Not Found" }, { status: 404 });
}
