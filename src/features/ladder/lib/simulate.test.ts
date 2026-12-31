import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LadderElement, SimStatus } from "../../../shared/types";

const calls = vi.hoisted(() => ({ discrete: vi.fn(), bit: vi.fn(), force: vi.fn(), release: vi.fn(async () => ({ ok: true, data: true })), update: vi.fn() }));
vi.mock("../../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, setDiscrete: calls.discrete, setMemoryBit: calls.bit, setForceValue: calls.force, releaseForceValue: calls.release, updateProgram: calls.update, getMemory: vi.fn(async () => ({ ok: false })) } };
});

import { plc } from "../../../shared/stores/plc.svelte";
import { turn, valueItems } from "./simulate";

const contact = (area: "discrete" | "memory_bit" | "coil", index = 0): LadderElement => ({ type: "contact_no", id: "c", address: { area, index } });
const settled = () => new Promise((done) => setTimeout(done, 0));

describe("a click in the simulation", () => {
  beforeEach(() => {
    plc.forces = [];
    plc.memory = { ...plc.memory, discrete_inputs: [false], memory_bits: [false], coils: [false] };
    for (const f of [calls.discrete, calls.bit]) f.mockReset().mockResolvedValue({ ok: true });
    calls.force.mockReset().mockImplementation(async (area, index, bit, value) => ({ ok: true, data: { area, index, bit, value } }));
  });

  it("turns an input and a marker over, without a force", async () => {
    expect(turn(contact("discrete"))).toBe(true);
    turn(contact("memory_bit"));
    await settled();
    expect(calls.discrete).toHaveBeenCalledWith(0, true);
    expect(calls.bit).toHaveBeenCalledWith(0, true);
    expect(calls.force).not.toHaveBeenCalled();
    expect(plc.memory.discrete_inputs[0]).toBe(true);
  });
  it("holds an output, and says so", async () => {
    turn(contact("coil"));
    await settled();
    expect(calls.force).toHaveBeenCalledWith("coil", 0, null, 1);
    expect(plc.message).toContain("wymuszone");
  });
  it("lets go of a forced bit", async () => {
    plc.forces = [{ area: "discrete", index: 0, value: 0 }];
    turn(contact("discrete"));
    await settled();
    expect(calls.release).toHaveBeenCalledWith("discrete", 0, null);
    expect(calls.force).not.toHaveBeenCalled();
    expect(calls.discrete).not.toHaveBeenCalled();
  });
  it("says when the program has overwritten the value", async () => {
    vi.useFakeTimers();
    plc.status = { run_state: "run" } as SimStatus;
    turn(contact("memory_bit"));
    await vi.advanceTimersByTimeAsync(1);
    plc.memory = { ...plc.memory, memory_bits: [false] };
    await vi.advanceTimersByTimeAsync(1000);
    vi.useRealTimers();
    plc.status = null;
    expect(plc.message).toContain("Program nadpisał M0");
  });
  it("opens the window for an element with several values", () => {
    const timer = { type: "ton", id: "t", preset_ms: 10, timer_index: 0 } as LadderElement;
    const open = vi.fn();
    expect(turn(timer)).toBe(false);
    void valueItems(timer, open)[0]!.run?.();
    expect(open).toHaveBeenCalled();
    expect(valueItems(contact("discrete"), open).map((i) => i.label)).toEqual(["Ustaw 1", "Ustaw 0", "Wymuś 1", "Wymuś 0"]);
    expect(valueItems(contact("coil"), open).map((i) => i.label)).toEqual(["Wymuś 1", "Wymuś 0"]);
  });
});

describe("an online change that is given up", () => {
  it("brings back the program that the PLC runs", async () => {
    calls.update.mockResolvedValue({ ok: true, data: { name: "x", version: "1", hash: "a".repeat(64), instruction_count: 1 } });
    plc.status = { run_state: "run" } as SimStatus;
    await plc.pushProgram();
    const before = JSON.stringify(plc.programs);
    plc.program = { ...plc.program, rungs: [{ id: "mine", enabled: true, comment: "", elements: [contact("discrete")], or_branches: [] }] };
    expect([plc.logicBehind, plc.canDiscardOnline]).toEqual([true, true]);
    calls.update.mockResolvedValue({ ok: false, error: "no" });
    await plc.pushProgram();
    expect([plc.logicBehind, !!plc.compileError]).toEqual([true, true]);
    plc.discardOnline();
    expect([JSON.stringify(plc.programs) === before, plc.logicBehind, plc.compileError]).toEqual([true, false, null]);
    plc.status = null;
  });
});
