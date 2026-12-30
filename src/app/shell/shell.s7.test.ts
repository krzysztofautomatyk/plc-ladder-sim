/** RUN, STOP and their lamp at the top belong to the PLC that one looks at. */
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
const { calls } = vi.hoisted(() => ({ calls: [] as string[] }));
vi.mock("../../shared/ipc/api", () => ({
  api: new Proxy({}, { get: (_, name: string) => vi.fn(async (action?: string) => {
    calls.push(name === "s7Control" ? `${name} ${action}` : name);
    if (name === "s7Load") return { ok: true, data: { state: "stop", mirror: "m1", blocks: 1, forces: [], events: [] } };
    if (name === "s7Control") return { ok: true, data: { state: action === "run" ? "run" : "stop", mirror: "m1", blocks: 1, forces: [], events: [] } };
    return { ok: false, error: "offline" };
  }) }),
  listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn(),
}));

beforeEach(() => {
  vi.resetModules();
  calls.length = 0;
});

async function open(view: "mirror" | "ladder") {
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { mirror } = await import("../../features/mirror/mirror.svelte");
  const { s7 } = await import("../../features/sim7/s7.svelte");
  const { shell } = await import("./shell.svelte");
  const { command } = await import("./commands");
  plc.mainProgram.program = { ...plc.mainProgram.program, metadata: { "tia:mirror": "m1" } };
  mirror.index = { cpus: [{ items: [] }], panels: [] } as never;
  plc.view = view;
  return { plc, mirror, s7, shell, command };
}

describe("RUN and STOP at the top", () => {
  it("run and show the S7 while one looks at its project", async () => {
    const { mirror, s7, shell, command } = await open("mirror");
    expect(mirror.id).toBe("m1");
    expect([shell.runState, command("start").disabled, command("stop").disabled]).toEqual(["stop", false, true]);
    await command("start").run();
    expect(calls).toContain("s7Load");
    expect(calls).toContain("s7Control run");
    expect(calls).not.toContain("startSimulation");
    expect([s7.running, shell.runState, command("start").disabled, command("stop").disabled]).toEqual([true, "run", true, false]);
    await command("stop").run();
    expect([shell.runState, command("start").disabled]).toEqual(["stop", false]);
    await s7.unload();
  });

  it("stay with the ladder when that is open", async () => {
    const { s7, plc, shell } = await open("mirror");
    await shell.start();
    plc.view = "ladder";
    expect([s7.running, shell.ofS7, shell.runState]).toEqual([true, false, "stop"]);
    // On a page that belongs to neither, the one that runs is shown.
    plc.view = "diagnostics";
    expect([shell.ofS7, shell.runState]).toEqual([true, "run"]);
    await s7.unload();
  });
});
