/**
 * The store retries a refused import or demo with a client-side program. The
 * editor must keep the old program until the backend accepts the new one.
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
  const refused = (error: string) => vi.fn(async () => ({ ok: false, error }));
  return {
    api: {
      importJson: refused("first refusal"),
      loadDemo: refused("first refusal"),
      updateProgram: refused("retry refusal"),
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

const initialName = "Water_Tank_Dual_Pump";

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

describe.each([
  {
    path: "importJsonFile()",
    act: (plc: Store["plc"]) => plc.importJsonFile(validFile()),
    candidate: "Imported_Program",
    failure: "Import failed: ",
    success: "Imported program (client parse)",
  },
  {
    path: "loadDemo()",
    act: (plc: Store["plc"]) => plc.loadDemo(),
    candidate: "Demo_Start_Stop",
    failure: "Demo load failed: ",
    success: "Demo program loaded",
  },
])("$path fallback", ({ act, candidate, failure, success }) => {
  it("keeps the editor program and shows the error when the retry is refused", async () => {
    const { plc, api } = await freshStore();
    expect(plc.program.name).toBe(initialName);

    await act(plc);

    expect(api.updateProgram).toHaveBeenCalledOnce();
    expect(api.updateProgram).toHaveBeenCalledWith(expect.objectContaining({ name: candidate }));
    expect(plc.program.name).toBe(initialName);
    expect(plc.message).toBe(`${failure}retry refusal`);
    expect(plc.status).toEqual(startup);
    expect(plc.busy).toBe(false);
  });

  it("shows the first error when the refused retry has no error text", async () => {
    const { plc, api } = await freshStore();
    api.updateProgram.mockResolvedValueOnce({ ok: false });

    await act(plc);

    expect(plc.message).toBe(`${failure}first refusal`);
  });

  it("shows the program and its hash only after the backend accepts the retry", async () => {
    const { plc, api } = await freshStore();
    let duringRetry: { name: string; busy: boolean } | undefined;
    api.updateProgram.mockImplementationOnce(async () => {
      duringRetry = { name: plc.program.name, busy: plc.busy };
      return {
        ok: true,
        data: { name: candidate, hash: "retry-hash", version: "1.0.1", instruction_count: 3 },
      };
    });

    await act(plc);

    expect(duringRetry).toEqual({ name: initialName, busy: true });
    expect(plc.program.name).toBe(candidate);
    expect(plc.status).toEqual({
      ...startup,
      program_hash: "retry-hash",
      program_version: "1.0.1",
    });
    expect(plc.busy).toBe(false);
    expect(plc.message).toBe(success);
  });
});

describe("importJsonFile() with a file that is not JSON", () => {
  it("keeps the program and shows the backend error", async () => {
    const { plc, api } = await freshStore();

    await plc.importJsonFile(new File(["not json"], "program.json"));

    expect(api.updateProgram).not.toHaveBeenCalled();
    expect(plc.message).toBe(
      "Program not imported. Choose a valid program JSON file. (first refusal)"
    );
    expect(plc.program.name).toBe(initialName);
    expect(plc.status).toEqual(startup);
  });
});
