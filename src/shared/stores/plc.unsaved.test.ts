/**
 * No store action loses unsaved edits silently: Export writes what the editor
 * shows, and the actions that replace the program, the tags or the Modbus map
 * ask first. Tags and map are test sources here; the backend mock keeps the
 * program it accepted.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LadderProgram, ModbusStatus, PlcSymbol, SimStatus } from "../types";

const backend = vi.hoisted(() => {
  const state = {
    program: null as unknown,
    writeEnabled: false,
  };
  return { state };
});

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", async () => {
  const { createDemoProgram } = await import("../samples/demoProgram");
  const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value));
  const ok = <T>(data: T) => ({ ok: true, data });
  const info = () => ok({ name: "p", version: "1", hash: "hash", instruction_count: 1 });
  const accept = (program: unknown) => {
    backend.state.program = copy(program);
    return info();
  };
  const status = (): SimStatus => ({
    running: false,
    run_state: "stop",
    cycle_ms: 20,
    scan_count: 0,
    last_scan_us: 0,
    program_hash: "",
    program_version: "",
    modbus_port: 5020,
    modbus_enabled: false,
    modbus_running: false,
    modbus_error: "",
    fault_code: 0,
    fault_message: "",
  });
  const modbus = (): ModbusStatus => ({
    enabled: false,
    running: false,
    port: 5020,
    bind: "127.0.0.1",
    write_enabled: backend.state.writeEnabled,
    last_error: "",
  });
  return {
    api: {
      getStatus: vi.fn(async () => ok(status())),
      stop: vi.fn(async () => ok(status())),
      updateProgram: vi.fn(async (program: LadderProgram) => accept(program)),
      checkProgram: vi.fn(async () => ok(null)),
      loadDemo: vi.fn(async () => accept(createDemoProgram())),
      importJson: vi.fn(async (json: string) => accept(JSON.parse(json))),
      getProgram: vi.fn(async () => ok(copy(backend.state.program))),
      exportJson: vi.fn(async () => ok(JSON.stringify(backend.state.program))),
      getSymbols: vi.fn(async () => ok({ symbols: [] })),
      setSymbols: vi.fn(async (symbols: PlcSymbol[]) => ok({ symbols: copy(symbols) })),
      getModbusStatus: vi.fn(async () => ok(modbus())),
      getModbusMap: vi.fn(async () =>
        ok({ entries: [], identity_fallback: true, write_protect_mode: "strict" })
      ),
      setModbusMap: vi.fn(async (map: unknown) => ok(copy(map))),
      setModbusWriteEnabled: vi.fn(async (allow: boolean) => {
        backend.state.writeEnabled = allow;
        return ok(modbus());
      }),
      startModbus: vi.fn(async () => ok({ ...modbus(), running: true })),
      setHolding: vi.fn(async () => ok(0)),
      setDiscrete: vi.fn(async () => ok(true)),
      getMemory: vi.fn(async () => ({ ok: false, error: "not mocked" })),
      getMemoryConfig: vi.fn(async () => ({ ok: false, error: "not mocked" })),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

const refused = (error: string) => ({ ok: false, error });

/** The last file that Export handed to the browser. */
let downloaded: Blob | null = null;

/** A store with the water tank loaded and accepted, plus clean tags and map sources. */
async function freshStore() {
  const { plc } = await import("./plc.svelte");
  const { unsaved } = await import("./unsaved.svelte");
  const { api } = await import("../ipc/api");
  const source = (id: "tags" | "modbusMap", label: string) => {
    const state = { dirty: false, reload: vi.fn(() => void (state.dirty = false)) };
    unsaved.register(id, { label, isDirty: () => state.dirty, reload: state.reload });
    return state;
  };
  const tags = source("tags", "Tagi PLC (niezapisane)");
  const map = source("modbusMap", "Mapa Modbus (niezapisana)");
  await plc.loadWaterTank();
  tags.reload.mockClear();
  map.reload.mockClear();
  vi.clearAllMocks();
  return { plc, unsaved, api: vi.mocked(api), tags, map };
}

type Store = Awaited<ReturnType<typeof freshStore>>;

const exported = async () => JSON.parse(await downloaded!.text()) as LadderProgram;
const networks = (plc: Store["plc"]) => plc.program.rungs.length;
const snapshot = (value: unknown) => JSON.parse(JSON.stringify(value));

const importedProgram: LadderProgram = {
  name: "Imported_Program",
  version: "1.0.0",
  description: "",
  rungs: [],
  metadata: {},
};
const file = () => new File([JSON.stringify(importedProgram)], "program.json");

const PROGRAM = "Program (niewyeksportowany)";

beforeEach(() => {
  vi.resetModules();
  // Reset, not clear: a refusal set by one test must not reach the next one.
  vi.resetAllMocks();
  backend.state.program = null;
  backend.state.writeEnabled = false;
  downloaded = null;
  vi.stubGlobal("document", {
    createElement: () => ({ href: "", download: "", click: () => {} }),
  });
  vi.spyOn(URL, "createObjectURL").mockImplementation((blob) => {
    downloaded = blob as Blob;
    return "blob:test";
  });
  vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {});
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("Export", () => {
  it("writes the editor program when the PLC has another one", async () => {
    const { plc, api } = await freshStore();
    const loaded = networks(plc);
    plc.addRung();

    await plc.exportJson();

    expect((await exported()).rungs.length).toBe(loaded + 1);
    expect(api.exportJson).not.toHaveBeenCalled();
    expect(plc.message).toBe("Exported editor program · not loaded into the PLC");
  });

  it("writes the backend text when the PLC has the editor program", async () => {
    const { plc, api } = await freshStore();
    api.exportJson.mockResolvedValueOnce({ ok: true, data: '{"name":"from-backend"}' });

    await plc.exportJson();

    expect(api.exportJson).toHaveBeenCalledOnce();
    expect(await exported()).toEqual({ name: "from-backend" });
    expect(plc.message).toBe("Exported program JSON");
  });

  it("writes the editor program when the backend refuses the export", async () => {
    const { plc, api } = await freshStore();
    api.exportJson.mockResolvedValueOnce(refused("no program"));

    await plc.exportJson();

    expect(await exported()).toEqual(snapshot(plc.program));
    expect(plc.message).toBe("Exported program JSON (client)");
  });

  it("goes to the backend after a load, which is not an export", async () => {
    const { plc, api } = await freshStore();
    plc.addRung();

    await plc.pushProgram();
    expect(plc.programDirty).toBe(true);
    await plc.exportJson();

    expect(api.exportJson).toHaveBeenCalledOnce();
    expect(plc.programDirty).toBe(false);
  });

  it("takes the editor program after a refused load", async () => {
    const { plc, api } = await freshStore();
    const loaded = networks(plc);
    plc.addRung();
    api.updateProgram.mockResolvedValueOnce(refused("audit log is full"));

    await plc.pushProgram();
    await plc.exportJson();

    expect(api.exportJson).not.toHaveBeenCalled();
    expect((await exported()).rungs.length).toBe(loaded + 1);
    expect(plc.programDirty).toBe(false);
  });

  it("does not count as saved when Import would refuse the file", async () => {
    const { plc, api } = await freshStore();
    plc.addRung();
    api.checkProgram.mockResolvedValueOnce(refused("rung rung_1 has no elements"));

    await plc.exportJson();

    expect(snapshot(api.checkProgram.mock.calls[0]?.[0])).toEqual(snapshot(plc.program));
    expect(await exported()).toEqual(snapshot(plc.program));
    expect(plc.programDirty).toBe(true);
    expect(plc.message).toBe(
      "Exported editor program · Import refuses this file until the program is fixed (rung rung_1 has no elements)"
    );
  });

  it("takes the edit made while the program was being loaded", async () => {
    const { plc, api } = await freshStore();
    let reply!: (value: Awaited<ReturnType<typeof api.updateProgram>>) => void;
    api.updateProgram.mockReturnValueOnce(new Promise((resolve) => (reply = resolve)));

    const pushed = plc.pushProgram();
    plc.addRung();
    reply({ ok: true, data: { name: "p", version: "1", hash: "hash", instruction_count: 1 } });
    await pushed;
    await plc.exportJson();

    expect(api.exportJson).not.toHaveBeenCalled();
    expect((await exported()).rungs.length).toBe(networks(plc));
  });

  it("takes the editor program after Demo when the program cannot be read back", async () => {
    const { plc, api } = await freshStore();
    api.getProgram.mockResolvedValueOnce(refused("no program"));

    await plc.loadDemo();
    await plc.exportJson();

    expect(api.exportJson).not.toHaveBeenCalled();
    expect((await exported()).name).toBe("Demo_Start_Stop");
  });

  it("keeps an edit made while the export is running unsaved", async () => {
    const { plc, api } = await freshStore();
    let reply!: (value: { ok: boolean; data: string }) => void;
    api.exportJson.mockReturnValueOnce(new Promise((resolve) => (reply = resolve)));

    const done = plc.exportJson();
    plc.addRung();
    reply({ ok: true, data: "{}" });
    await done;

    expect(plc.programDirty).toBe(true);
  });
});

const projectLoads = [
  {
    action: "Water Tank",
    act: (plc: Store["plc"]) => plc.loadWaterTank(),
    call: "updateProgram" as const,
    name: "Water_Tank_Dual_Pump",
    refuse: (api: Store["api"]) => {
      api.updateProgram.mockResolvedValue(refused("refused"));
    },
  },
  {
    action: "Demo",
    act: (plc: Store["plc"]) => plc.loadDemo(),
    call: "loadDemo" as const,
    name: "Demo_Start_Stop",
    refuse: (api: Store["api"]) => {
      api.loadDemo.mockResolvedValue(refused("refused"));
      api.updateProgram.mockResolvedValue(refused("refused"));
    },
  },
  {
    action: "Import",
    act: (plc: Store["plc"]) => plc.importJsonFile(file()),
    call: "importJson" as const,
    name: "Imported_Program",
    refuse: (api: Store["api"]) => {
      api.importJson.mockResolvedValue(refused("refused"));
      api.updateProgram.mockResolvedValue(refused("refused"));
    },
  },
];

describe.each(projectLoads)("$action with an edited program", ({ act, call, name, refuse }) => {
  /** RUN, another view and an edit: everything that the action would change. */
  async function edited() {
    const store = await freshStore();
    const { plc } = store;
    plc.addRung();
    plc.status = { ...plc.status!, running: true, run_state: "run" };
    plc.view = "tags";
    plc.message = "before";
    return { ...store, program: snapshot(plc.program) };
  }

  function expectUntouched({ plc, api, program }: Awaited<ReturnType<typeof edited>>) {
    for (const command of ["stop", "updateProgram", "loadDemo", "importJson"] as const) {
      expect(api[command]).not.toHaveBeenCalled();
    }
    expect(plc.view).toBe("tags");
    expect(plc.message).toBe("before");
    expect(snapshot(plc.program)).toEqual(program);
  }

  it("asks before it does anything and Keep editing changes nothing", async () => {
    const store = await edited();

    const done = act(store.plc);
    expect(store.unsaved.question).toEqual([PROGRAM]);
    expectUntouched(store);

    store.unsaved.answer(false);
    await done;
    expectUntouched(store);
  });

  it("runs after Discard changes and leaves nothing unsaved", async () => {
    const { plc, unsaved, api } = await edited();

    const done = act(plc);
    expect(unsaved.question).toEqual([PROGRAM]);
    unsaved.answer(true);
    await done;

    expect(api[call]).toHaveBeenCalledOnce();
    expect(plc.program.name).toBe(name);
    expect(unsaved.anyDirty).toBe(false);
  });

  it("keeps the editor program unsaved when the backend refuses", async () => {
    const { plc, unsaved, api, program } = await edited();
    refuse(api);

    const done = act(plc);
    unsaved.answer(true);
    await done;

    expect(snapshot(plc.program)).toEqual(program);
    expect(plc.programDirty).toBe(true);
  });
});

describe("the selected network after a load", () => {
  it.each(projectLoads)("is one of the new program: $action", async ({ act }) => {
    const { plc, unsaved } = await freshStore();
    plc.addRung();
    plc.selectedBranch = 0;

    const done = act(plc);
    unsaved.answer(true);
    await done;

    const ids = plc.program.rungs.map((rung) => rung.id);
    expect(plc.selectedRungId === null || ids.includes(plc.selectedRungId)).toBe(true);
    expect(plc.selectedBranch).toBeNull();
  });

  it("forgets the branch also when the networks keep their ids", async () => {
    const { plc } = await freshStore();
    plc.selectedRungId = plc.program.rungs[1].id;
    plc.selectedBranch = 0;
    plc.selectedParallel = { groupId: "gone", branch: 1 };

    await plc.refreshProgramFromBackend();

    expect(plc.selectedBranch).toBeNull();
    expect(plc.selectedParallel).toBeNull();
  });

  it("stays when the same program is read back", async () => {
    const { plc } = await freshStore();
    const second = plc.program.rungs[1].id;
    plc.selectedRungId = second;

    await plc.refreshProgramFromBackend();

    expect(plc.selectedRungId).toBe(second);
  });
});

describe("Water Tank with unsaved tags and map", () => {
  it.each([
    { writes: false, asked: ["Tagi PLC (niezapisane)", "Mapa Modbus (niezapisana)"], mapReloads: 1 },
    { writes: true, asked: ["Tagi PLC (niezapisane)"], mapReloads: 0 },
  ])("asks only about what it replaces, writes $writes", async ({ writes, asked, mapReloads }) => {
    const { plc, unsaved, tags, map } = await freshStore();
    await plc.setModbusWriteEnabled(writes);
    tags.dirty = true;
    map.dirty = true;

    const done = plc.loadWaterTank();
    expect(unsaved.question).toEqual(asked);
    unsaved.answer(true);
    await done;

    expect(tags.reload).toHaveBeenCalledOnce();
    expect(map.reload).toHaveBeenCalledTimes(mapReloads);
  });

  it("keeps the tags and their draft when the backend refuses them", async () => {
    const { plc, unsaved, api, tags } = await freshStore();
    plc.symbols = [];
    tags.dirty = true;
    api.setSymbols.mockResolvedValueOnce(refused("tags refused"));

    const done = plc.loadWaterTank();
    unsaved.answer(true);
    await done;

    expect(plc.symbols).toEqual([]);
    expect(tags.reload).not.toHaveBeenCalled();
    expect(plc.message).toMatch(/^PLC tags not replaced: tags refused · /);
  });

  it("keeps the map draft when the backend refuses the map", async () => {
    const { plc, unsaved, api, map } = await freshStore();
    map.dirty = true;
    api.setModbusMap.mockResolvedValueOnce(refused("overlap"));

    const done = plc.loadWaterTank();
    unsaved.answer(true);
    await done;

    expect(map.reload).not.toHaveBeenCalled();
    expect(plc.message).toContain("overlap");
  });
});

describe("Mapa rejestrów with an unsaved map", () => {
  it("asks first and Keep editing calls nothing", async () => {
    const { plc, unsaved, api, map } = await freshStore();
    map.dirty = true;

    const done = plc.applyWaterTankMap();
    expect(unsaved.question).toEqual(["Mapa Modbus (niezapisana)"]);
    unsaved.answer(false);
    await done;

    expect(api.setModbusMap).not.toHaveBeenCalled();
    expect(api.setModbusWriteEnabled).not.toHaveBeenCalled();
    expect(api.startModbus).not.toHaveBeenCalled();
    expect(map.reload).not.toHaveBeenCalled();
  });

  it("reloads the map draft after Discard changes", async () => {
    const { plc, unsaved, map } = await freshStore();
    map.dirty = true;

    const done = plc.applyWaterTankMap();
    expect(unsaved.question).toEqual(["Mapa Modbus (niezapisana)"]);
    unsaved.answer(true);
    await done;

    expect(map.reload).toHaveBeenCalledOnce();
  });

  it("keeps the map draft when the backend refuses the map", async () => {
    const { plc, unsaved, api, map } = await freshStore();
    map.dirty = true;
    api.setModbusMap.mockResolvedValueOnce(refused("overlap"));

    const done = plc.applyWaterTankMap();
    unsaved.answer(true);
    await done;

    expect(map.reload).not.toHaveBeenCalled();
  });
});

describe("without unsaved edits", () => {
  it.each([
    ...projectLoads.map(({ action, act }) => ({ action, act })),
    { action: "Mapa rejestrów", act: (plc: Store["plc"]) => plc.applyWaterTankMap() },
  ])("$action does not ask", async ({ act }) => {
    const { plc, unsaved } = await freshStore();

    const done = act(plc);

    expect(unsaved.question).toBeNull();
    await done;
  });

  it("does not ask at startup, even with an edited program", async () => {
    const { plc, unsaved } = await freshStore();
    plc.addRung();

    const done = plc.init();
    expect(unsaved.question).toBeNull();
    await done;
    plc.destroy();

    expect(unsaved.question).toBeNull();
    expect(unsaved.anyDirty).toBe(false);
  });
});

describe("a reverted edit is clean", () => {
  it.each([
    {
      edit: "a network added and removed",
      change: (plc: Store["plc"]) => plc.addRung(),
      revert: (plc: Store["plc"]) => plc.removeRung(plc.program.rungs.at(-1)!.id),
    },
    {
      edit: "a label set and cleared",
      change: (plc: Store["plc"]) => plc.setElementLabel("some_element", "x"),
      revert: (plc: Store["plc"]) => plc.setElementLabel("some_element", ""),
    },
    {
      edit: "the version changed and restored",
      change: (plc: Store["plc"]) => (plc.program.version = `${plc.program.version}-x`),
      revert: (plc: Store["plc"]) => (plc.program.version = plc.program.version.slice(0, -2)),
    },
  ])("after $edit", async ({ change, revert }) => {
    const { plc, unsaved } = await freshStore();

    change(plc);
    expect(plc.programDirty).toBe(true);
    expect(unsaved.anyDirty).toBe(true);

    revert(plc);
    expect(plc.programDirty).toBe(false);
    expect(unsaved.anyDirty).toBe(false);
  });

  it("with a null key in place of a missing one", async () => {
    const { plc } = await freshStore();
    const before = snapshot(plc.program);
    const program = snapshot(plc.program) as LadderProgram;
    const contact = program.rungs
      .flatMap((rung) => rung.elements)
      .find((node) => node.type === "contact_no" && node.address.bit === undefined);
    if (contact?.type !== "contact_no") throw new Error("no contact without a bit");
    contact.address.bit = null;

    plc.program = program;

    expect(snapshot(plc.program)).not.toEqual(before);
    expect(plc.programDirty).toBe(false);
  });
});
