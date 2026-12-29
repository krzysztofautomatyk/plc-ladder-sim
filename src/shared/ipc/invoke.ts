/** The way to the backend, and to the stand-in of the browser. */
import { mockInvoke } from "./mock";
import type { CommandResult } from "../types";

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<CommandResult<T>> {
  try {
    const { invoke: tauriInvoke, isTauri } = await import("@tauri-apps/api/core");
    // The environment decides, never the error text: a failed IPC call in Tauri
    // must stay visible and must not turn into mock data.
    if (!isTauri()) {
      // Only a browser loads the example with its answers.
      if (/^(tia_|s7_example)/.test(cmd)) {
        const answer = (await import("./mockTia")).mockTia(cmd, args);
        if (answer) return answer as CommandResult<T>;
      }
      if (cmd.startsWith("github_")) return (await import("./mockGithub")).mockGithub(cmd, args) as CommandResult<T>;
      return mockInvoke<T>(cmd, args);
    }
    return await tauriInvoke<CommandResult<T>>(cmd, args);
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : String(e) };
  }
}
