import { expect, test } from "bun:test";

import { PackageGraph, WorkspacePackage, type Tegami } from "tegami";

import { describePlan, resolvePlan, stepOutputs } from "./plan.ts";

type PublishStatus = Awaited<ReturnType<Tegami["getPublishStatus"]>>["status"];

class Chart extends WorkspacePackage {
  readonly manager = "helm";
  readonly name = "inari";
  readonly path = process.cwd();
  readonly version = "0.3.4";
}

function graph(): PackageGraph {
  const packages = new PackageGraph([new Chart()]);
  packages.registerGroup("edge", {});
  packages.registerGroup("controller-chart", {});
  return packages;
}

function release(
  statuses: Record<string, PublishStatus>,
  { pending = false } = {},
): Pick<Tegami, "draft" | "getPublishStatus"> {
  return {
    async draft() {
      const chart = new Chart().initDraft();
      if (pending) chart.type = "patch";
      return { hasPending: () => pending, getPackageDraft: () => chart } as unknown as Awaited<
        ReturnType<Tegami["draft"]>
      >;
    },
    async getPublishStatus({ packages = [] } = {}) {
      return { status: statuses[packages.join()] ?? "none" };
    },
  };
}

test("versions pending changes before it resumes an older publish", async () => {
  const plan = await resolvePlan(release({ "group:edge": "pending" }, { pending: true }), graph());

  expect(plan).toEqual({
    action: "version",
    changes: [{ id: "helm:inari", from: "0.3.4", to: "0.3.5" }],
  });
  expect(describePlan(plan)).toContain("helm:inari 0.3.4 → 0.3.5");
  expect(stepOutputs(plan)).toBe("action=version\ngroups=[]\n");
});

test("resumes only the groups that did not finish", async () => {
  const plan = await resolvePlan(
    release({ "group:edge": "success", "group:controller-chart": "pending" }),
    graph(),
  );

  expect(plan).toEqual({ action: "publish", groups: ["controller-chart"] });
  expect(stepOutputs(plan)).toBe('action=publish\ngroups=["controller-chart"]\n');
});

test.each(["success", "none"] as const)("does nothing when every group is %s", async (status) => {
  const plan = await resolvePlan(
    release({ "group:edge": status, "group:controller-chart": status }),
    graph(),
  );

  expect(plan).toEqual({ action: "none" });
  expect(stepOutputs(plan)).toBe("action=none\ngroups=[]\n");
});
