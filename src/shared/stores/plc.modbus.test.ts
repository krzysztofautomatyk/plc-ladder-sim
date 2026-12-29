/**
 * Start, project load and import must never enable SCADA writes, start or stop
 * the Modbus server — neither directly nor later (timer, un-awaited promise).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LadderProgram, ModbusMapSnapshot, ModbusStatus, PlcSymbol } from "../types";

const backend = vi.hoisted(() => {
  const state = {
    status: {} as ModbusStatus,
    map: {} as ModbusMapSnapshot,
  };
  const reset = () => {
    state.status = {
      enabled: false,
      running: false,
      port: 5021,
      bind: "127.0.0.1",
      write_enabled: false,
      last_error: "",
    };
    state.map = { entries: [], identity_fallback: true, write_protect_mode: "strict" };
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
  const unused = () => vi.fn(async () => ({ ok: false, error: "not mocked" }));
  const status = () => ok({ ...state.status });
  const info = () => ok({ hash: "0123456789abcdef", version: "1.0.0", instruction_count: 3 });
  return {
    api: {
      getStatus: unused(),
      getMemory: unused(),
      getMemoryConfig: unused(),
      stop: unused(),
      loadDemo: vi.fn(async () => info()),
      importJson: vi.fn(async () => info()),
      updateProgram: vi.fn(async () => info()),
      getProgram: vi.fn(async () => ok(null)),
      setHolding: vi.fn(async (_address: number, value: number) => ok(value)),
      setDiscrete: vi.fn(async (_address: number, value: boolean) => ok(value)),
      getSymbols: vi.fn(async () => ok({ symbols: [] })),
      setSymbols: vi.fn(async (symbols: PlcSymbol[]) => ok({ symbols })),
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
  const { api } = await import("../ipc/api");
  // Only after the imports: module loading must run on real timers.
  vi.useFakeTimers();
  return { plc, api: vi.mocked(api) };
}

type Store = Awaited<ReturnType<typeof freshStore>>;

/** Puts the backend into one of the states a user may have chosen. */
function userSets(running: boolean, write_enabled: boolean): ModbusStatus {
  Object.assign(backend.state.status, { enabled: running, running, write_enabled });
  return { ...backend.state.status };
}

async function expectModbusUntouched(api: Store["api"], before: ModbusStatus) {
  // Let delayed and un-awaited calls happen before looking.
  await vi.advanceTimersByTimeAsync(60_000);
  expect(api.setModbusWriteEnabled).not.toHaveBeenCalled();
  expect(api.startModbus).not.toHaveBeenCalled();
  expect(api.stopModbus).not.toHaveBeenCalled();
  expect(backend.state.status).toEqual(before);
}

const modbusStates = [
  { running: false, write_enabled: false },
  { running: false, write_enabled: true },
  { running: true, write_enabled: false },
  { running: true, write_enabled: true },
];

const importedProgram: LadderProgram = {
  name: "Imported_Program",
  version: "1.0.0",
  description: "",
  rungs: [],
  metadata: {},
};
const validFile = () => new File([JSON.stringify(importedProgram)], "program.json");

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  backend.reset();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("cold start", () => {
  it.each(modbusStates)(
    "leaves running=$running write_enabled=$write_enabled and shows it",
    async ({ running, write_enabled }) => {
      const before = userSets(running, write_enabled);
      const { plc, api } = await freshStore();

      await plc.init();

      await expectModbusUntouched(api, before);
      expect(plc.modbus).toEqual(before);
    }
  );
});

describe("Water Tank load", () => {
  it.each(modbusStates)(
    "leaves running=$running write_enabled=$write_enabled and shows it",
    async ({ running, write_enabled }) => {
      const before = userSets(running, write_enabled);
      const { plc, api } = await freshStore();

      await plc.loadWaterTank();

      await expectModbusUntouched(api, before);
      expect(plc.modbus).toEqual(before);
    }
  );

  it("reports a rejected map without claiming that the server or writes are on", async () => {
    const before = userSets(false, false);
    const { plc, api } = await freshStore();
    api.setModbusMap.mockResolvedValueOnce({ ok: false, error: "overlap" });

    await plc.loadWaterTank();

    await expectModbusUntouched(api, before);
    expect(plc.message).toContain("overlap");
    expect(plc.message).not.toMatch(/MB ON|writes ON/);
  });
});

describe.each([
  {
    path: "Demo, backend ok",
    arrange: () => {},
    act: (plc: Store["plc"]) => plc.loadDemo(),
    program: "Demo_Start_Stop",
    message: /^Demo program loaded$/,
  },
  {
    path: "Demo, backend error",
    arrange: (api: Store["api"]) => {
      api.loadDemo.mockResolvedValueOnce({ ok: false, error: "demo refused" });
    },
    act: (plc: Store["plc"]) => plc.loadDemo(),
    program: "Demo_Start_Stop",
    message: /^Demo program loaded$/,
  },
  {
    path: "import, backend ok",
    arrange: () => {},
    act: (plc: Store["plc"]) => plc.importJsonFile(validFile()),
    program: "Imported_Program",
    message: /^Imported program$/,
  },
  {
    path: "import, backend error, valid JSON",
    arrange: (api: Store["api"]) => {
      api.importJson.mockResolvedValueOnce({ ok: false, error: "import refused" });
    },
    act: (plc: Store["plc"]) => plc.importJsonFile(validFile()),
    program: "Imported_Program",
    message: /^Imported program \(client parse\)$/,
  },
  {
    path: "import, backend error, invalid JSON",
    arrange: (api: Store["api"]) => {
      api.importJson.mockResolvedValueOnce({ ok: false, error: "import refused" });
    },
    act: (plc: Store["plc"]) => plc.importJsonFile(new File(["{ not json"], "program.json")),
    // The program from before the import stays.
    program: "Water_Tank_Dual_Pump",
    message: /^Program not imported\. Choose a valid program JSON file\. \(import refused\)$/,
  },
])("$path", ({ arrange, act, program, message }) => {
  it.each(modbusStates)(
    "leaves running=$running write_enabled=$write_enabled",
    async ({ running, write_enabled }) => {
      const before = userSets(running, write_enabled);
      const { plc, api } = await freshStore();
      arrange(api);

      await act(plc);

      await expectModbusUntouched(api, before);
      expect(plc.program.name).toBe(program);
      expect(plc.message).toMatch(message);
    }
  );
});
