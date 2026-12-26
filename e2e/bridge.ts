// Starts the real backend, with an empty progress file that lives only in memory.

import { spawn } from "node:child_process";
import { join } from "node:path";
import { createInterface } from "node:readline";

const PROGRAM = join(
  import.meta.dirname,
  "../target/debug/examples/browser_bridge" +
    (process.platform === "win32" ? ".exe" : ""),
);

export interface Bridge {
  address: string;
  stop: () => void;
}

export async function startBridge(
  environment: Record<string, string> = {},
): Promise<Bridge> {
  const child = spawn(PROGRAM, {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...process.env, ...environment },
  });
  const stop = () => child.kill();
  // Also when a test fails before it can clean up.
  process.once("exit", stop);
  const address = await new Promise<string>((resolve, reject) => {
    createInterface(child.stdout).once("line", resolve);
    child.once("error", reject);
    child.once("exit", (code) => {
      reject(new Error(`The backend ended with code ${code ?? "none"}.`));
    });
  });
  return { address, stop };
}
