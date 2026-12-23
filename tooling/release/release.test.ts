import { expect, test } from "bun:test";

import type { PackageGraph } from "tegami";

import { createRelease } from "./release.ts";

test("gives every versioned package a release group", async () => {
  let graph: PackageGraph | undefined;
  await createRelease({
    plugins: [
      {
        name: "probe",
        initDraft() {
          graph = this.graph;
        },
      },
    ],
  }).draft();

  const members = Object.fromEntries(
    graph!.getGroups().map(({ name, packages }) => [name, packages.map(({ id }) => id).toSorted()]),
  );
  expect(members).toEqual({
    edge: [
      "cargo:inari",
      "cargo:inari-agent-client",
      "cargo:inari-device-center",
      "msix:inari-device-center",
      "pip:inari",
      "pip:inari-brand",
      "pip:inari-print-contracts",
    ],
    "controller-chart": ["helm:inari"],
  });

  // A new crate or Python package lands here until it gets a group or an `ignore` entry.
  const ungrouped = graph!.getPackages().filter((pkg) => !pkg.group);
  expect(ungrouped.map(({ id }) => id)).toEqual([]);
});
