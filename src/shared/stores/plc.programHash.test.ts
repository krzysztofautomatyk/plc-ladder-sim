/**
 * The footer shows `status.program_hash`, so every path that loads a program
 * must update it (and the version) with what the backend returned.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LadderProgram, SimStatus } from "../types";

const startup = vi.hoisted(
  (): SimStatus => ({
    running: false,
    run_state: "stop",
    cycle_ms: 20,
    scan_count: 42,
    last_scan_us: 137,
    program_hash: "startup-hash",
    program_version: "0.0.1",
    modbus_port: 5020,
    modbus_enabled: false,
    modbus_running: false,
    modbus_error: "",
    fault_code: 0,
    fault_message: "",
  })
);

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => {
  const unused = () => vi.fn(async () => ({ ok: false, error: "not mocked" }));
  // A different hash per call shows which response reached the status.
  const info = (hash: string, version: string) =>
    vi.fn(async () => ({
      ok: true,
      data: { name: "P", hash, version, instruction_count: 3 },
    }));
  return {
    api: {
      updateProgram: info("update-hash", "1.0.1"),
      loadDemo: info("demo-hash", "1.0.2"),
      importJson: info("import-hash", "1.0.3"),
      getStatus: unused(),
      stop: unused(),
      getProgram: unused(),
      getMemory: unused(),
      getMemoryConfig: unused(),
      setHolding: unused(),
      setDiscrete: unused(),
      getSymbols: unused(),
      setSymbols: unused(),
      getModbusStatus: unused(),
      getModbusMap: unused(),
      setModbusMap: unused(),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

/** A fresh store, holding the startup status, with the mocks it was built against. */
async function freshStore() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../ipc/api");
  plc.status = { ...startup };
  return { plc, api: vi.mocked(api) };
}

type Store = Awaited<ReturnType<typeof freshStore>>;

/** The startup status with only the program identity replaced. */
const withProgram = (program_hash: string, program_version: string): SimStatus => ({
  ...startup,
  program_hash,
  program_version,
});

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
});

describe("program hash in the status", () => {
  it("shows the Water Tank hash after a cold start", async () => {
    const { plc, api } = await freshStore();
    plc.status = null;
    api.getStatus.mockResolvedValueOnce({ ok: true, data: { ...startup } });

    await plc.init();

    expect(plc.program.name).toBe("Water_Tank_Dual_Pump");
    expect(plc.status).toEqual(withProgram("update-hash", "1.0.1"));
  });

  it.each([
    {
      path: "loadWaterTank()",
      act: (plc: Store["plc"]) => plc.loadWaterTank(),
      hash: "update-hash",
      version: "1.0.1",
    },
    {
      path: "loadDemo()",
      act: (plc: Store["plc"]) => plc.loadDemo(),
      hash: "demo-hash",
      version: "1.0.2",
    },
    {
      path: "importJsonFile()",
      act: (plc: Store["plc"]) => plc.importJsonFile(validFile()),
      hash: "import-hash",
      version: "1.0.3",
    },
    {
      path: "pushProgram()",
      act: (plc: Store["plc"]) => plc.pushProgram(),
      hash: "update-hash",
      version: "1.0.1",
    },
  ])("$path puts the backend hash and version in the status", async ({ act, hash, version }) => {
    const { plc } = await freshStore();

    await act(plc);

    expect(plc.status).toEqual(withProgram(hash, version));
  });

  it("stops a running program and then shows the Water Tank hash", async () => {
    const { plc, api } = await freshStore();
    plc.status = { ...startup, running: true, run_state: "run" };
    // The status returned by stop() still names the previous program.
    api.stop.mockResolvedValueOnce({ ok: true, data: { ...startup } });

    await plc.loadWaterTank();

    expect(api.stop).toHaveBeenCalledOnce();
    expect(plc.status).toEqual(withProgram("update-hash", "1.0.1"));
  });

  it("keeps the previous hash when the backend rejects Water Tank", async () => {
    const { plc, api } = await freshStore();
    api.updateProgram.mockResolvedValueOnce({ ok: false, error: "compile refused" });

    await plc.loadWaterTank();

    expect(plc.message).toContain("compile refused");
    expect(plc.status).toEqual(startup);
  });
});
