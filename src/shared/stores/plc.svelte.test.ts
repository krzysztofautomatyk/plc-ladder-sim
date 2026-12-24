/**
 * PlcStore against a stateful api mock: a cold start and a Water Tank load must
 * leave the Modbus server and the SCADA write gate as the user set them.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createWaterTankModbusMap } from "../lib/waterTankModbusMap";
import {
  createWaterTankSymbols,
  WATER_TANK_MEMORY_SEED,
} from "../lib/waterTankProgram";
import type { ModbusMapSnapshot, ModbusStatus, PlcSymbol } from "../lib/types";

const backend = vi.hoisted(() => {
  const state = {
    status: {} as ModbusStatus,
    map: {} as ModbusMapSnapshot,
    symbols: [] as PlcSymbol[],
  };
  const reset = () => {
    state.status = {
      enabled: false,
      running: false,
      port: 5020,
      bind: "127.0.0.1",
      write_enabled: false,
      last_error: "",
    };
    state.map = { entries: [], identity_fallback: true, write_protect_mode: "strict" };
    state.symbols = [];
  };
  return { state, reset };
});

vi.mock("../lib/api", () => {
  const { state } = backend;
  const ok = <T>(data: T) => ({ ok: true, data });
  const status = () => ok({ ...state.status });
  return {
    api: {
      getStatus: vi.fn(async () => ({ ok: false, error: "not mocked" })),
      getMemory: vi.fn(async () => ({ ok: false, error: "not mocked" })),
      getMemoryConfig: vi.fn(async () => ({ ok: false, error: "not mocked" })),
      stop: vi.fn(async () => ({ ok: false, error: "not mocked" })),
      updateProgram: vi.fn(async () => ok({ hash: "mock", version: "1.0.0" })),
      setHolding: vi.fn(async (_address: number, value: number) => ok(value)),
      setDiscrete: vi.fn(async (_address: number, value: boolean) => ok(value)),
      getSymbols: vi.fn(async () => ok({ symbols: state.symbols })),
      setSymbols: vi.fn(async (symbols: PlcSymbol[]) => {
        state.symbols = symbols;
        return ok({ symbols });
      }),
      getModbusMap: vi.fn(async () => ok(state.map)),
      setModbusMap: vi.fn(async (map: ModbusMapSnapshot) => {
        state.map = map;
        return ok(map);
      }),
      getModbusStatus: vi.fn(async () => status()),
      setModbusWriteEnabled: vi.fn(async (allow: boolean) => {
        state.status.write_enabled = allow;
        return status();
      }),
      startModbus: vi.fn(async () => {
        state.status.enabled = true;
        state.status.running = true;
        return status();
      }),
      stopModbus: vi.fn(async () => {
        state.status.enabled = false;
        state.status.running = false;
        return status();
      }),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

/** A fresh store together with the mocks it was built against. */
async function freshStore() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../lib/api");
  return { plc, api: vi.mocked(api) };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  backend.reset();
});

describe("cold start", () => {
  it("leaves the Modbus server stopped and SCADA writes disabled", async () => {
    const { plc, api } = await freshStore();

    await plc.init();

    expect(api.setModbusWriteEnabled).not.toHaveBeenCalled();
    expect(api.startModbus).not.toHaveBeenCalled();
    expect(plc.modbus.running).toBe(false);
    expect(plc.modbus.write_enabled).toBe(false);
  });

  it("still delivers the Water Tank program, seeds, symbols and register map", async () => {
    const { plc, api } = await freshStore();

    await plc.init();

    expect(api.updateProgram).toHaveBeenCalledTimes(1);
    expect(api.updateProgram.mock.calls[0][0].name).toBe("Water_Tank_Dual_Pump");
    for (const [addr, val] of Object.entries(WATER_TANK_MEMORY_SEED.holdings)) {
      expect(api.setHolding).toHaveBeenCalledWith(Number(addr), val);
    }
    for (const [addr, val] of Object.entries(WATER_TANK_MEMORY_SEED.discretes)) {
      expect(api.setDiscrete).toHaveBeenCalledWith(Number(addr), val);
    }
    expect(plc.symbols.map((s) => s.name)).toEqual(createWaterTankSymbols().map((s) => s.name));
    expect(api.setModbusMap).toHaveBeenCalledWith(createWaterTankModbusMap());
    expect(plc.modbusMap.entries).toEqual(createWaterTankModbusMap().entries);
  });
});

describe("manual Water Tank load", () => {
  it.each([
    { running: false, write_enabled: false, label: "MB OFF :5021 · writes OFF" },
    { running: false, write_enabled: true, label: "MB OFF :5021 · writes ON" },
    { running: true, write_enabled: false, label: "MB ON :5021 · writes OFF" },
    { running: true, write_enabled: true, label: "MB ON :5021 · writes ON" },
  ])(
    "keeps running=$running write_enabled=$write_enabled and reports it",
    async ({ running, write_enabled, label }) => {
      Object.assign(backend.state.status, {
        enabled: running,
        running,
        write_enabled,
        port: 5021,
      });
      const before = { ...backend.state.status };
      const { plc, api } = await freshStore();

      await plc.loadWaterTank();

      expect(api.setModbusWriteEnabled).not.toHaveBeenCalled();
      expect(api.startModbus).not.toHaveBeenCalled();
      expect(api.stopModbus).not.toHaveBeenCalled();
      expect(backend.state.status).toEqual(before);
      expect(plc.modbus).toEqual(before);
      expect(plc.message).toContain(label);
    }
  );

  it("says the Modbus status is unavailable when it cannot be read", async () => {
    const { plc, api } = await freshStore();
    api.getModbusStatus.mockResolvedValueOnce({ ok: false, error: "ipc down" });

    await plc.loadWaterTank();

    expect(plc.message).toContain("Modbus status unavailable");
    expect(plc.message).toContain("ipc down");
    expect(plc.message).not.toContain("writes ON");
    expect(plc.message).not.toContain("writes OFF");
  });
});
