import { x } from "tinyexec";

const TIMEOUT_MS = 120_000;

/** Runs a command and throws with its output when it fails. */
export async function run(command: string, args: string[]): Promise<void> {
  const { exitCode, stdout, stderr } = await execute(command, args);
  if (exitCode === 0) return;
  throw new Error(`${command} ${args[0]} failed:\n${`${stdout}\n${stderr}`.trim()}`);
}

/** Runs a command whose exit code is the answer. A timeout is not an answer, so it throws. */
export async function succeeds(command: string, args: string[]): Promise<boolean> {
  return (await execute(command, args)).exitCode === 0;
}

async function execute(command: string, args: string[]) {
  const invocation = x(command, args, { timeout: TIMEOUT_MS });
  const result = await invocation;
  if (invocation.killed) throw new Error(`${command} ${args[0]} timed out.`);
  return result;
}
