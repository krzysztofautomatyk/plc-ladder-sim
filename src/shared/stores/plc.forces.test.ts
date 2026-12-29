import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MemorySnapshot } from "../types";

const memory = (coils: boolean[]): MemorySnapshot => ({
  coils,
  discrete_inputs: Array(32).fill(false),
  holding_registers: Array(64).fill(0),
  input_registers: Array(32).fill(0),
  memory_bits: Array(32).fill(false),
  memory_words: Array(32).fill(0),
  timer_et: Array(16).fill(0),
  timer_q: Array(16).fill(false),
  counter_cv: Array(16).fill(0),
  counter_q: Array(16).fill(false),
  run_state: "stop",
  scan_count: 0,
  last_scan_us: 0,
  cycle_ms: 20,
  program_hash: "",
  program_version: "",
  fault_code: 0,
  fault_message: "",
});

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => {
  const ok = <T>(data: T) => ({ ok: true as const, data });
  return {
    api: {
      setForceValue: vi.fn(async (area, index, bit, value) => ({
        ok: true,
        data: { area, index, bit, value },
      })),
      releaseForceValue: vi.fn(async () => ok(true)),
      releaseAllForces: vi.fn(async () => ok(1)),
      getForces: vi.fn(async () => ok([])),
      getMemory: vi.fn(async () => ok(memory([true]))),
    },
    listenScanTick: vi.fn(),
    listenMemory: vi.fn(),
    listenFault: vi.fn(),
  };
});

let stores: Array<{ destroy: () => void }> = [];

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});

afterEach(() => {
  for (const store of stores.splice(0)) store.destroy();
});

describe("process-image forces in the store", () => {
  it("sets, updates and releases a force and refreshes the memory image", async () => {
    const { plc } = await import("./plc.svelte");
    const { api } = await import("../ipc/api");
    stores.push(plc);
    const mocked = vi.mocked(api);

    await expect(plc.setForce("coil", 0, 1, null)).resolves.toBe(true);
    expect(mocked.setForceValue).toHaveBeenCalledWith("coil", 0, null, 1);
    expect(plc.forces).toEqual([{ area: "coil", index: 0, bit: null, value: 1 }]);
    expect(plc.memory.coils[0]).toBe(true);

    await plc.setForce("coil", 0, 0, null);
    expect(plc.forces).toHaveLength(1);
    expect(plc.forces[0]?.value).toBe(0);

    await expect(plc.releaseForce("coil", 0, null)).resolves.toBe(true);
    expect(plc.forces).toEqual([]);
    expect(mocked.releaseForceValue).toHaveBeenCalledWith("coil", 0, null);
  });

  it("releases all forces at once", async () => {
    const { plc } = await import("./plc.svelte");
    const { api } = await import("../ipc/api");
    stores.push(plc);
    const mocked = vi.mocked(api);

    await plc.setForce("memory_bit", 3, 1, null);
    await expect(plc.releaseAllForces()).resolves.toBe(1);
    expect(plc.forces).toEqual([]);
    expect(mocked.releaseAllForces).toHaveBeenCalledTimes(1);
  });
});
