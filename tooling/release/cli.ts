import type { Tegami } from "tegami";
import { runCli } from "tegami/cli";

import { candidateCommand } from "./candidate.ts";
import { planCommand } from "./plan.ts";
import { createRelease } from "./release.ts";

const release: Tegami = createRelease({
  plugins: [planCommand(() => release), candidateCommand()],
});

await runCli(release);
