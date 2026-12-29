/**
 * PlcStore against a stateful api mock: a cold start and a Water Tank load must
 * leave the Modbus server and the SCADA write gate as the user set them, and
 * keep the user's Modbus map while a client may be writing through it.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createWaterTankModbusMap } from "../samples/waterTankModbusMap";
import {
  createWaterTankSymbols,
  WATER_TANK_MEMORY_SEED,
} from "../samples/waterTankProgram";
import type {
  LadderElement,
  ModbusMapSnapshot,
  ModbusStatus,
  PlcSymbol,
  RungNode,
} from "../types";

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
    // A recognisable user map, so a test can tell that it was not touched.
    state.map = {
      entries: [
        {
          id: "user_rule",
          enabled: true,
          mapping_type: "direct",
          symbol_name: "USER_TAG",
          plc_area: "holding",
          plc_start: 7,
          plc_bit_offset: 0,
          modbus_table: "holding",
          modbus_start: 7,
          length: 1,
          is_write_protected: false,
          comment: "user rule",
        },
      ],
      identity_fallback: true,
      write_protect_mode: "silent_drop",
    };
    state.symbols = [];
  };
  return { state, reset };
});

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => {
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
      setModbusPort: vi.fn(async (port: number) => {
        state.status.port = port;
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
  const { api } = await import("../ipc/api");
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
      const userMap = structuredClone(backend.state.map);
      const { plc, api } = await freshStore();

      await plc.loadWaterTank();

      expect(api.setModbusWriteEnabled).not.toHaveBeenCalled();
      expect(api.startModbus).not.toHaveBeenCalled();
      expect(api.stopModbus).not.toHaveBeenCalled();
      expect(backend.state.status).toEqual(before);
      expect(plc.modbus).toEqual(before);
      expect(plc.message).toContain(label);

      if (write_enabled) {
        expect(api.setModbusMap).not.toHaveBeenCalled();
        expect(backend.state.map).toEqual(userMap);
        expect(plc.message).toMatch(/^Modbus map kept/);
        expect(plc.message).toContain("Mapa rejestrów");
      } else {
        expect(backend.state.map).toEqual(createWaterTankModbusMap());
        expect(plc.message).toMatch(/^Modbus map replaced/);
      }
    }
  );

  it("keeps the user map on init when writes are already on", async () => {
    // As after a window reload: the backend keeps its state, the store is new.
    backend.state.status.write_enabled = true;
    const userMap = structuredClone(backend.state.map);
    const { plc, api } = await freshStore();

    await plc.init();

    expect(api.setModbusMap).not.toHaveBeenCalled();
    expect(backend.state.map).toEqual(userMap);
    expect(plc.modbusMap).toEqual(userMap);
  });

  it("says the Modbus status is unavailable when it cannot be read", async () => {
    const { plc, api } = await freshStore();
    api.getModbusStatus.mockResolvedValueOnce({ ok: false, error: "ipc down" });

    await plc.loadWaterTank();

    expect(api.setModbusMap).not.toHaveBeenCalled();
    expect(plc.message).toMatch(/^Modbus map kept/);
    expect(plc.message).toContain("Modbus status unavailable");
    expect(plc.message).toContain("ipc down");
    expect(plc.message).not.toContain("writes ON");
    expect(plc.message).not.toContain("writes OFF");
  });
});

describe("apply Water Tank map", () => {
  it("installs the map, enables writes and starts the server", async () => {
    const { plc } = await freshStore();

    await plc.applyWaterTankMap();

    expect(backend.state.map).toEqual(createWaterTankModbusMap());
    expect(backend.state.status.write_enabled).toBe(true);
    expect(backend.state.status.running).toBe(true);
    expect(plc.message).toContain("MB ON :5020 · writes ON");
  });

  it("does not start a server that is already running", async () => {
    Object.assign(backend.state.status, { enabled: true, running: true });
    const { plc, api } = await freshStore();

    await plc.applyWaterTankMap();

    expect(api.startModbus).not.toHaveBeenCalled();
    expect(plc.message).toContain("MB ON :5020 · writes ON");
  });

  it("enables and starts nothing when the map cannot be saved", async () => {
    const before = structuredClone(backend.state);
    const { plc, api } = await freshStore();
    api.setModbusMap.mockResolvedValueOnce({ ok: false, error: "overlap" });

    await plc.applyWaterTankMap();

    expect(api.setModbusWriteEnabled).not.toHaveBeenCalled();
    expect(api.startModbus).not.toHaveBeenCalled();
    expect(backend.state).toEqual(before);
    expect(plc.message).toContain("overlap");
    expect(plc.message).not.toContain("writes ON");
    expect(plc.message).not.toContain("MB ON");
  });

  it("still starts the server and reports it when writes cannot be enabled", async () => {
    const { plc, api } = await freshStore();
    api.setModbusWriteEnabled.mockResolvedValueOnce({ ok: false, error: "gate refused" });

    await plc.applyWaterTankMap();

    expect(api.startModbus).toHaveBeenCalledTimes(1);
    expect(plc.message).toContain("MB ON :5020 · writes OFF");
    expect(plc.message).toContain("gate refused");
  });

  it("reports the server as off when it cannot be started", async () => {
    const { plc, api } = await freshStore();
    api.startModbus.mockResolvedValueOnce({ ok: false, error: "port busy" });

    await plc.applyWaterTankMap();

    expect(plc.message).toContain("MB OFF :5020 · writes ON");
    expect(plc.message).toContain("port busy");
  });

  it("claims no state when the final status read fails", async () => {
    const { plc, api } = await freshStore();
    api.getModbusStatus.mockResolvedValueOnce({ ok: false, error: "ipc down" });

    await plc.applyWaterTankMap();

    expect(plc.message).toContain("Modbus status unavailable: ipc down");
    expect(plc.message).not.toMatch(/MB (ON|OFF)|writes (ON|OFF)/);
  });
});

describe("busy Modbus port", () => {
  const error = "bind 5020: Address already in use (os error 48)";

  it.each(["startModbus", "setModbusPort"] as const)(
    "shows the bind error and a stopped server after %s",
    async (action) => {
      backend.state.status.last_error = error;
      const { plc, api } = await freshStore();
      plc.modbus = { ...backend.state.status, enabled: true, running: true, last_error: "" };
      api[action].mockResolvedValueOnce({ ok: false, error });

      await (action === "startModbus" ? plc.startModbus() : plc.setModbusPort(5020));

      expect(plc.message).toBe(error);
      expect(plc.modbus).toEqual(backend.state.status);
      expect(plc.modbus.running).toBe(false);
    }
  );
});

describe("jumpToRung (Search usage navigation)", () => {
  it("opens the target program, selects its network and requests editor focus", async () => {
    const { plc } = await freshStore();
    const unit = plc.programs.find((p) => p.kind === "program")!;
    const rung = unit.program.rungs[1]!;

    expect(plc.jumpToRung(unit.id, rung.id, "cmp1")).toBe(true);
    expect(plc.activeProgramId).toBe(unit.id);
    expect(plc.view).toBe("ladder");
    expect(plc.selectedRungId).toBe(rung.id);
    expect(plc.selectedBranch).toBeNull();
    expect(plc.selectedParallel).toBeNull();
    expect(plc.rungFocusRequest).toMatchObject({
      rungId: rung.id,
      elementId: "cmp1",
    });

    const seq = plc.rungFocusRequest?.seq;
    expect(plc.jumpToRung("missing-program", rung.id)).toBe(false);
    expect(plc.rungFocusRequest?.seq).toBe(seq);
  });
});

describe("timer numbers of inserted blocks", () => {
  type Plc = Awaited<ReturnType<typeof freshStore>>["plc"];

  /** A store whose only network is empty apart from `elements`, and selected. */
  async function oneRungStore(elements: RungNode[] = []) {
    const { plc } = await freshStore();
    plc.program = {
      ...plc.program,
      rungs: [{ id: "r1", comment: "", enabled: true, elements, or_branches: [] }],
    };
    plc.selectedRungId = "r1";
    return plc;
  }

  const timerNumbers = (plc: Plc): number[] =>
    plc.program.rungs
      .flatMap((r): LadderElement[] => [
        ...r.elements.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n])),
        ...r.or_branches.flat(),
      ])
      .flatMap((el) => ("timer_index" in el ? [el.timer_index] : []));

  const series = async () => {
    const plc = await oneRungStore();
    plc.insertInstruction("ton");
    plc.insertInstruction("ton");
    return plc;
  };
  const palette = async () => {
    const plc = await oneRungStore();
    plc.addElement("r1", "ton");
    plc.addElement("r1", "ton");
    return plc;
  };
  const orBranch = async () => {
    const plc = await oneRungStore();
    plc.addOrBranch("r1");
    plc.addToOrBranch("r1", 0, "ton");
    plc.addToOrBranch("r1", 0, "ton");
    return plc;
  };
  const parallelBranch = async () => {
    const plc = await oneRungStore([{ type: "parallel", id: "par", branches: [[], []] }]);
    plc.selectedParallel = { groupId: "par", branch: 0 };
    plc.insertInstruction("ton");
    plc.selectedParallel = { groupId: "par", branch: 1 };
    plc.insertInstruction("ton");
    return plc;
  };

  it.each<[string, () => Promise<Plc>]>([
    ["series", series],
    ["network palette", palette],
    ["OR branch", orBranch],
    ["parallel branch", parallelBranch],
  ])("gives inserted timers different numbers: %s", async (_path, insertTwo) => {
    const plc = await insertTwo();

    expect(timerNumbers(plc).join()).toBe("0,1");
  });
});
