/** Applying a project of an AI client: what is replaced, in which order, and what stops it. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LadderProgram, ProjectParts, PlcSymbol } from "../types";

const calls: string[] = [];
const reply = (name: string, data?: unknown) =>
  vi.fn(async (...args: unknown[]) => {
    calls.push(`${name}(${JSON.stringify(args)})`);
    return { ok: true, data: data === undefined ? args[0] : data };
  });
const make = () => ({
  stop: reply("stop", { running: false, run_state: "stop", scan_count: 1 }),
  updateProgram: reply("updateProgram", { name: "AI", version: "1", hash: "h", instruction_count: 1 }),
  setDiscrete: reply("setDiscrete"),
  setMemoryBit: reply("setMemoryBit"),
  setHolding: reply("setHolding"),
  setMemoryWord: reply("setMemoryWord"),
  setSymbols: vi.fn(async (symbols: PlcSymbol[]) => {
    calls.push(`setSymbols(${symbols.map((s) => s.name)})`);
    return { ok: true, data: { symbols } };
  }),
  setModbusMap: reply("setModbusMap"),
  resetMemory: reply("resetMemory", { run_state: "stop", scan_count: 0 }),
  getStatus: vi.fn(async () => ({ ok: false })),
  getMemory: vi.fn(async () => ({ ok: false })),
});
let api = make();
// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => ({
  get api() {
    return api;
  },
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

const program: LadderProgram = {
  name: "AI", version: "1.0.0", description: "", metadata: {},
  rungs: [{ id: "ai_rung_0", comment: "", enabled: true, or_branches: [], elements: [
    { type: "contact_no", id: "n0_1", address: { area: "discrete", index: 0 } },
    { type: "coil", id: "n0_2", address: { area: "coil", index: 0 } },
  ] }],
};
const tag = (name: string, index: number): PlcSymbol => ({
  id: name, name, area: "coil", index, data_type: "bool", comment: "", address_display: `Q${index}`,
});
const parts = (over: Partial<ProjectParts> = {}): ProjectParts => ({
  program,
  tags: [tag("Motor", 0)],
  seeds: [
    { area: "holding", index: 5, value: 80 },
    { area: "discrete", index: 1, value: 1 },
  ],
  map: { entries: [], identity_fallback: false, write_protect_mode: "strict" },
  ...over,
});

async function store() {
  const { plc } = await import("./plc.svelte");
  const { unsaved } = await import("./unsaved.svelte");
  return { plc, unsaved };
}
const names = () => calls.map((c) => c.split("(")[0]);

beforeEach(() => {
  vi.resetModules();
  calls.length = 0;
  api = make();
});

describe("applyProject", () => {
  it("stops the simulation, then loads the program, the values, the tags and the map", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    plc.status = { run_state: "run", running: true } as never;
    plc.symbols = [tag("Old", 7)];
    expect(await plc.applyProject(parts())).toEqual([]);
    expect(names()).toEqual(["stop", "updateProgram", "setHolding", "setDiscrete", "setSymbols", "setModbusMap"]);
    expect(calls).toContain("setHolding([5,80])");
    expect(calls).toContain("setDiscrete([1,true])");
    expect(calls).toContain("setSymbols(Motor)");
    expect(plc.program.name).toBe("AI");
    expect(plc.busy).toBe(false);
  });

  it("changes nothing when the user keeps unsaved edits", async () => {
    const { plc, unsaved } = await store();
    const ask = vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(false);
    expect(await plc.applyProject(parts())).toBeNull();
    expect(ask).toHaveBeenCalledWith(["program", "tags", "modbusMap"]);
    expect(calls).toEqual([]);
  });

  it("changes nothing else when the program is refused", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    api.updateProgram = vi.fn(async () => ({ ok: false, error: "compile error" })) as never;
    expect(await plc.applyProject(parts())).toEqual(["Program: compile error"]);
    expect(calls).toEqual([]);
    expect(plc.busy).toBe(false);
  });

  it("tells about every part that failed", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    api.setHolding = vi.fn(async () => ({ ok: false, error: "no" })) as never;
    api.setModbusMap = vi.fn(async () => ({ ok: false, error: "overlap" })) as never;
    expect(await plc.applyProject(parts())).toEqual(["R5: no", "Mapa Modbus: overlap"]);
  });

  it("adds tags without a program to the ones there are, and leaves RUN alone", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    plc.status = { run_state: "run", running: true } as never;
    plc.symbols = [tag("Old", 7)];
    expect(await plc.applyProject(parts({ program: null, map: null, seeds: [] }))).toEqual([]);
    expect(calls).toEqual(["setSymbols(Old,Motor)"]);
  });

  it("clears the memory of a new program before the values are set, if asked to", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    await plc.applyProject(parts(), true);
    expect(names().slice(0, 3)).toEqual(["updateProgram", "resetMemory", "setHolding"]);
  });

  it("changes nothing when the simulation does not stop", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    plc.status = { run_state: "run", running: true } as never;
    api.stop = vi.fn(async () => ({ ok: false, error: "stuck" })) as never;
    expect(await plc.applyProject(parts())).toHaveLength(1);
    expect(calls).toEqual([]);
  });

  it("can put back what it replaced", async () => {
    const { plc, unsaved } = await store();
    vi.spyOn(unsaved, "confirmDiscard").mockResolvedValue(true);
    const old = plc.program.name;
    plc.symbols = [tag("Old", 7)];
    await plc.applyProject(parts());
    expect(plc.program.name).toBe("AI");
    await plc.restoreProject();
    expect(plc.program.name).toBe(old);
    expect(plc.symbols.map((t) => t.name)).toEqual(["Old"]);
    expect(plc.projectBefore).toBeNull();
  });
});
