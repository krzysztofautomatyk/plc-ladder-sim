/**
 * Workspace catalog: multiple independent projects, favorites, quick switch,
 * persistence, crash recovery catalog and layout docking.
 */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  LadderProgram,
  MemoryConfig,
  MemorySnapshot,
  ModbusMapSnapshot,
  PlcSymbol,
  ProjectFile,
} from "../types";
import { createStarterProjects } from "../samples/sampleProjects";

const backend = vi.hoisted(() => {
  const memory = (): MemorySnapshot => ({
    coils: Array(256).fill(false),
    discrete_inputs: Array(256).fill(false),
    holding_registers: Array(256).fill(0),
    input_registers: Array(32).fill(0),
    memory_bits: Array(256).fill(false),
    memory_words: Array(256).fill(0),
    timer_et: Array(256).fill(0),
    timer_q: Array(256).fill(false),
    counter_cv: Array(256).fill(0),
    counter_q: Array(256).fill(false),
    run_state: "stop",
    scan_count: 0,
    last_scan_us: 0,
    cycle_ms: 20,
    program_hash: "",
    program_version: "",
    fault_code: 0,
    fault_message: "",
  });
  const state = {
    workspace: null as string | null,
    savedProject: null as string | null,
    projectJson: null as string | null,
    program: null as LadderProgram | null,
    updateCalls: [] as LadderProgram[],
    symbols: [] as PlcSymbol[],
    map: { entries: [], identity_fallback: true, write_protect_mode: "strict" } as ModbusMapSnapshot,
    config: { inputs: 128, outputs: 128, markers: 1024, data16: 1024, data32: 0, internal16: 1024, timers: 64, counters: 64 } as MemoryConfig,
    seeds: [] as Array<{ call: string; index: number; value: number | boolean }>,
    forces: [] as unknown[],
    setForceCalls: 0,
    saveWorkspaceCalls: 0,
    saveProjectCalls: 0,
    memory: memory(),
  };
  return { state, memory };
});

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => {
  const ok = <T>(data: T) => ({ ok: true, data });
  return {
    api: {
      getStatus: vi.fn(async () =>
        ok({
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
        }),
      ),
      getMemory: vi.fn(async () => ok(backend.state.memory)),
      getSymbols: vi.fn(async () => ok({ symbols: backend.state.symbols })),
      setSymbols: vi.fn(async (symbols: PlcSymbol[]) => {
        backend.state.symbols = symbols;
        return ok({ symbols });
      }),
      getModbusStatus: vi.fn(async () =>
        ok({
          enabled: false,
          running: false,
          port: 5020,
          bind: "127.0.0.1",
          write_enabled: false,
          last_error: "",
        }),
      ),
      getModbusMap: vi.fn(async () => ok(backend.state.map)),
      setModbusMap: vi.fn(async (map: ModbusMapSnapshot) => {
        backend.state.map = map;
        return ok(map);
      }),
      getMemoryConfig: vi.fn(async () =>
        ok({
          config: backend.state.config,
          limits: { inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256 },
          register_pool: 4096,
        }),
      ),
      setMemoryConfig: vi.fn(async (config: MemoryConfig) => {
        backend.state.config = config;
        return ok({
          config,
          limits: { inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256 },
          register_pool: 4096,
        });
      }),
      updateProgram: vi.fn(async (program: LadderProgram) => {
        backend.state.program = program;
        backend.state.updateCalls.push(program);
        return ok({ name: program.name, version: program.version, hash: "hash_ok", instruction_count: program.rungs.length });
      }),
      checkProgram: vi.fn(async () => ok(null)),
      resetMemory: vi.fn(async () => {
        backend.state.memory = backend.memory();
        return ok(backend.state.memory);
      }),
      setDiscrete: vi.fn(async (index: number, value: boolean) => {
        backend.state.seeds.push({ call: "setDiscrete", index, value });
        return ok(value);
      }),
      setMemoryBit: vi.fn(async (index: number, value: boolean) => {
        backend.state.seeds.push({ call: "setMemoryBit", index, value });
        return ok(value);
      }),
      setHolding: vi.fn(async (index: number, value: number) => {
        backend.state.seeds.push({ call: "setHolding", index, value });
        return ok(value);
      }),
      setMemoryWord: vi.fn(async (index: number, value: number) => {
        backend.state.seeds.push({ call: "setMemoryWord", index, value });
        return ok(value);
      }),
      saveProject: vi.fn(async (json: string) => {
        backend.state.saveProjectCalls += 1;
        backend.state.projectJson = json;
        backend.state.savedProject = json;
        return ok("app/project.json");
      }),
      loadSavedProject: vi.fn(async () => ok(backend.state.savedProject)),
      saveWorkspace: vi.fn(async (json: string) => {
        backend.state.saveWorkspaceCalls += 1;
        backend.state.workspace = json;
        return ok("app/workspace.json");
      }),
      loadWorkspace: vi.fn(async () => ok(backend.state.workspace)),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

function workspaceWith(
  projects: ProjectFile[],
  lastProjectId: string | null | undefined,
  favorites?: string[],
) {
  return JSON.stringify({
    schema: "plc-ladder-sim-workspace",
    version: 1,
    projects,
    favorites: favorites ?? projects.map((p) => p.id!),
    lastProjectId: lastProjectId ?? null,
    theme: "system",
  });
}

function resetBackend() {
  backend.state.workspace = null;
  backend.state.savedProject = null;
  backend.state.projectJson = null;
  backend.state.program = null;
  backend.state.updateCalls = [];
  backend.state.symbols = [];
  backend.state.map = { entries: [], identity_fallback: true, write_protect_mode: "strict" };
  backend.state.config = { inputs: 128, outputs: 128, markers: 1024, data16: 1024, data32: 0, internal16: 1024, timers: 64, counters: 64 };
  backend.state.seeds = [];
  backend.state.setForceCalls = 0;
  backend.state.saveWorkspaceCalls = 0;
  backend.state.saveProjectCalls = 0;
  backend.state.memory = backend.memory();
}

async function store() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../ipc/api");
  return { plc, api: vi.mocked(api) };
}

const [transport, demo] = createStarterProjects();

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
  resetBackend();
});

describe("workspace catalog and project switching", () => {
  it("restores the last project, favorites and theme from the workspace", async () => {
    backend.state.workspace = JSON.stringify({
      schema: "plc-ladder-sim-workspace",
      version: 1,
      projects: [transport, demo],
      favorites: [demo.id, transport.id],
      lastProjectId: transport.id,
      theme: "light",
    });
    const { plc, api } = await store();
    await plc.init();
    plc.destroy();

    expect(plc.projectName).toBe("Transport 5 Stations");
    expect(plc.projectId).toBe(transport.id);
    expect(plc.activeProjectId).toBe(transport.id);
    expect(plc.theme).toBe("light");
    expect(plc.projects).toHaveLength(2);
    expect(plc.favorites).toEqual([demo.id, transport.id]);
    expect(plc.programs.map((p) => p.name)).toEqual(["Main", "Transport", "Operator", "Auxiliary"]);
    expect(plc.activeProgramId).toBe("tr_prog_transport");
    expect(plc.symbols).toHaveLength(21);
    expect(plc.watchTables).toHaveLength(2);
    expect(plc.selectedWatchTableId).toBe("tr_wt_line");
    expect(plc.watchMode).toBe("work");
    expect(plc.watchWidth).toBe(470);
    expect(plc.programDirty).toBe(false);
    expect(plc.watchDirty).toBe(false);
    const pushed = api.updateProgram.mock.calls[0][0];
    expect(pushed.name).toBe("Transport 5 Stations");
    expect(pushed.rungs).toHaveLength(10); // 7 Transport + 2 Operator + 1 Auxiliary
  });

  it("isolates projects and switches in one call while keeping edits in the catalog", async () => {
    backend.state.workspace = workspaceWith([transport, demo], transport.id);
    const { plc, api } = await store();
    await plc.init();
    plc.destroy();
    api.updateProgram.mockClear();

    // Edit Transport: new program, watch table, project state.
    plc.addProgram("Extra");
    expect(plc.programs.map((p) => p.name)).toContain("Extra");
    plc.setWatchMode("edit");
    const table = plc.watchTables[0];
    plc.addWatchSection(table.id, "Local");
    expect(plc.watchDirty).toBe(true);

    expect(await plc.openProject(demo.id!)).toBe(true);
    expect(plc.projectId).toBe(demo.id);
    expect(plc.projectName).toBe("Demo Start Stop");
    expect(plc.programs.map((p) => p.name)).toEqual(["Main", "Demo_Start_Stop"]);
    expect(plc.watchTables).toHaveLength(1);
    expect(plc.programs.some((p) => p.name === "Extra")).toBe(false);
    expect(api.updateProgram.mock.calls.at(-1)?.[0].name).toBe("Demo_Start_Stop");
    const savedAfterSwitch = JSON.parse(backend.state.workspace!);
    expect(savedAfterSwitch.lastProjectId).toBe(demo.id);
    expect(savedAfterSwitch.projects.find((p: ProjectFile) => p.id === transport.id).programs.some((p: { name: string }) => p.name === "Extra")).toBe(true);

    // Back to Transport: its independent edits are still there.
    expect(await plc.openProject(transport.id!)).toBe(true);
    expect(plc.programs.map((p) => p.name)).toContain("Extra");
    expect(plc.watchTables[0].sections.some((s) => s.name === "Local")).toBe(true);
    expect(plc.watchMode).toBe("edit");
    expect(plc.projectName).toBe("Transport 5 Stations");
  });

  it("creates, duplicates, renames and deletes projects, and keeps the history", async () => {
    const { plc } = await store();
    await plc.init();
    plc.destroy();

    expect(plc.projects).toHaveLength(3);
    expect(plc.favorites).toHaveLength(3);

    await plc.newProject("Line 2");
    expect(plc.projects).toHaveLength(4);
    expect(plc.projectName).toBe("Line 2");
    expect(plc.programs.map((p) => p.name)).toEqual(["Main", "Program_1"]);
    const line2Id = plc.activeProjectId!;
    expect(line2Id).toBeTruthy();

    const copyId = await plc.duplicateProject(line2Id, "Line 2 Copy");
    expect(copyId).toBeTruthy();
    expect(plc.projects).toHaveLength(5);
    expect(plc.projectName).toBe("Line 2 Copy");
    expect(plc.projectId).toBe(copyId);
    expect(plc.projects.find((p) => p.id === copyId)?.name).toBe("Line 2 Copy");

    // The history has the one that was opened last on top, also after a restart.
    const { projectHistory } = await import("../../app/projects/history");
    expect(projectHistory()[0]).toMatchObject({ id: copyId, opened: true });
    await plc.openProject(demo.id!);
    expect(projectHistory()[0]!.id).toBe(demo.id);
    expect(JSON.parse(backend.state.workspace!).opened).toHaveProperty(demo.id!);
    await plc.openProject(copyId!);

    expect(plc.renameProject(copyId!, "Renamed Line")).toBe(true);
    expect(plc.projectName).toBe("Renamed Line");
    expect(plc.projects.find((p) => p.id === copyId)?.name).toBe("Renamed Line");
    expect(plc.renameProject(transport.id!, "Renamed Line")).toBe(false);

    expect(await plc.deleteProject(copyId!)).toBe(true);
    expect(plc.projects.some((p) => p.id === copyId)).toBe(false);
    expect(plc.activeProjectId).toBeTruthy();
    const ws = JSON.parse(backend.state.workspace!);
    expect(ws.projects).toHaveLength(4);
    expect(ws.lastProjectId).toBe(plc.activeProjectId);
  });

  it("saves a versioned .plcproj project, Auto Save and close/reopen", async () => {
    backend.state.workspace = workspaceWith([transport, demo], transport.id);
    const { plc, api } = await store();
    await plc.init();
    plc.destroy();
    api.updateProgram.mockClear();

    plc.setWatchDock("floating", true);
    plc.setWatchFloating({ x: 120, y: 90, width: 500, height: 620 });
    plc.setWatchWidth(480);
    plc.watchMode = "edit";
    expect(plc.watchDirty).toBe(true);
    expect(await plc.saveProject()).toBeNull();

    expect(api.saveProject).toHaveBeenCalledOnce();
    const saved = JSON.parse(backend.state.projectJson!) as ProjectFile;
    expect(saved.schema).toBe("plc-ladder-sim-project");
    expect(saved.version).toBe(2);
    expect(saved.format).toBe("plcproj");
    expect(saved.id).toBe(transport.id);
    expect(saved.programs?.map((p) => p.name)).toEqual(["Main", "Transport", "Operator", "Auxiliary"]);
    expect(saved.program.name).toBe("Transport");
    expect(saved.watchTables[0].sections[0].items[0].tagId).toBe("tr_t_start");
    expect(saved.layout?.watchDock).toBe("floating");
    expect(saved.layout?.watchWidth).toBe(480);
    expect(saved.layout?.watchFloating).toEqual({ x: 120, y: 90, width: 500, height: 620 });
    expect(plc.programDirty).toBe(false);
    expect(plc.watchDirty).toBe(false);
    const ws = JSON.parse(backend.state.workspace!);
    expect(ws.projects.find((p: ProjectFile) => p.id === transport.id).id).toBe(transport.id);

    // Auto Save writes only when dirty.
    plc.addRung();
    expect(plc.programDirty).toBe(true);
    expect(await plc.autoSaveProject()).toBe(true);
    expect(api.saveProject).toHaveBeenCalledTimes(2);
    expect(await plc.autoSaveProject()).toBe(false);

    // Close keeps the project in the catalog; reopening restores it.
    await plc.closeProject();
    expect(plc.projects.some((p) => p.id === transport.id)).toBe(true);
    expect(await plc.openProject(transport.id!)).toBe(true);
    expect(plc.projectName).toBe("Transport 5 Stations");
    expect(plc.programs).toHaveLength(4);
  });

  it("re-ids an imported project whose id collides instead of overwriting the existing one", async () => {
    backend.state.workspace = workspaceWith([transport, demo], transport.id);
    const { plc } = await store();
    await plc.init();
    plc.destroy();

    const colliding = JSON.parse(JSON.stringify(demo)) as ProjectFile;
    colliding.id = transport.id;
    colliding.name = "Transport 5 Stations";
    expect(await plc.importProjectJson(JSON.stringify(colliding))).toBe(true);
    expect(plc.projectId).not.toBe(transport.id);
    expect(plc.projectName).toContain("(imported)");
    expect(plc.projects).toHaveLength(3);
    const original = plc.projects.find((p) => p.id === transport.id);
    expect(original?.name).toBe("Transport 5 Stations");
    expect(original?.programs?.map((p) => p.name)).toEqual(["Main", "Transport", "Operator", "Auxiliary"]);
  });

  it("loads a saved project with an invalid or cyclic call graph so the user can fix it", async () => {
    const broken = JSON.parse(JSON.stringify(transport)) as ProjectFile;
    const transportUnit = broken.programs!.find((p) => p.name === "Transport")!;
    const operatorUnit = broken.programs!.find((p) => p.name === "Operator")!;
    transportUnit.calls = [operatorUnit.id];
    operatorUnit.calls = [transportUnit.id];
    backend.state.workspace = workspaceWith([broken, demo], broken.id);
    const { plc, api } = await store();
    await plc.init();
    plc.destroy();

    expect(plc.projectId).toBe(broken.id);
    expect(plc.projectName).toBe("Transport 5 Stations");
    expect(plc.programs.find((p) => p.name === "Transport")?.calls).toEqual([operatorUnit.id]);
    expect(plc.programGraphErrors.join(" ")).toContain("Cyclic call");
    expect(plc.compileError?.text).toContain("Program call graph");
    expect(plc.programDirty).toBe(false);
    expect(api.updateProgram).not.toHaveBeenCalled();
  });

  it("aborts a project switch when the workspace catalog cannot be saved", async () => {
    backend.state.workspace = workspaceWith([transport, demo], transport.id);
    const { plc, api } = await store();
    await plc.init();
    plc.destroy();
    api.updateProgram.mockClear();
    api.saveWorkspace.mockResolvedValueOnce({ ok: false, error: "disk full" });

    expect(await plc.openProject(demo.id!)).toBe(false);
    expect(plc.projectId).toBe(transport.id);
    expect(plc.projectName).toBe("Transport 5 Stations");
    expect(plc.message).toContain("Workspace not saved: disk full");
    expect(api.updateProgram).not.toHaveBeenCalled();
  });

  it("keeps a project that it cannot read and writes it back", async () => {
    const strange = { schema: "something newer", name: "Line 7" };
    const text = JSON.parse(workspaceWith([transport, demo], transport.id));
    text.projects.splice(1, 0, strange);
    backend.state.workspace = JSON.stringify(text);
    const { plc } = await store();
    await plc.init();
    plc.destroy();

    expect(plc.projects.map((p) => p.id)).toEqual([transport.id, demo.id]);
    expect(plc.message).toContain("Line 7");
    expect(await plc.persistWorkspace()).toBeNull();
    const saved = JSON.parse(backend.state.workspace!);
    expect(saved.projects).toHaveLength(2);
    expect(saved.unreadable).toEqual([strange]);
  });

  it("does not put samples in place of projects when the last one does not open", async () => {
    backend.state.workspace = workspaceWith([transport, demo], transport.id);
    const { plc, api } = await store();
    api.updateProgram.mockResolvedValueOnce({ ok: false, error: "no engine" });
    await plc.init();
    plc.destroy();

    expect(plc.message).toContain("no engine");
    expect(plc.projects.map((p) => p.id)).toEqual([transport.id, demo.id]);
    expect(JSON.parse(backend.state.workspace!).projects).toHaveLength(2);
  });

  it("says that the saved work was not read, also after the sample is there", async () => {
    const { plc, api } = await store();
    api.loadWorkspace.mockResolvedValueOnce({ ok: false, error: "no rights" });
    await plc.init();
    plc.destroy();
    expect(plc.projects.length).toBeGreaterThan(0);
    expect(plc.message).toContain("could not be read (no rights)");
  });

  it("does not call a project saved when the list of projects was not", async () => {
    backend.state.workspace = workspaceWith([transport, demo], transport.id);
    const { plc, api } = await store();
    await plc.init();
    plc.destroy();
    plc.addProgram("New one");
    api.saveWorkspace.mockResolvedValueOnce({ ok: false, error: "disk full" });
    expect(await plc.saveProject()).toBe("disk full");
    expect(plc.programDirty).toBe(true);
    expect(plc.message).toContain("disk full");
    expect(await plc.saveProject()).toBeNull();
    expect(plc.programDirty).toBe(false);
  });

  it("imports a .plcproj/JSON project as the active project", async () => {
    const { plc } = await store();
    await plc.init();
    plc.destroy();

    const imported = JSON.parse(JSON.stringify(demo)) as ProjectFile;
    imported.name = "Imported Demo";
    imported.id = "prj_imported_demo";
    expect(await plc.importProjectJson(JSON.stringify(imported))).toBe(true);
    expect(plc.projectId).toBe("prj_imported_demo");
    expect(plc.projectName).toBe("Imported Demo");
    expect(plc.programs.map((p) => p.name)).toEqual(["Main", "Demo_Start_Stop"]);
    expect(plc.projects.some((p) => p.id === "prj_imported_demo")).toBe(true);
    expect(plc.message).toContain("Imported project");
  });
});

describe("Watch / Force panel layout", () => {
  it("docks, floats, resizes and hides the Watch/Force panel and persists layout", async () => {
    const { plc } = await store();
    await plc.init();
    plc.destroy();

    plc.setWatchDock("floating", true);
    plc.setWatchFloating({ x: 10, y: 20, width: 430, height: 520 });
    expect(plc.watchDock).toBe("floating");
    expect(plc.watchFloating).toEqual({ x: 10, y: 20, width: 430, height: 520 });
    plc.setWatchWidth(9999);
    expect(plc.watchWidth).toBe(720);
    plc.setWatchWidth(1);
    expect(plc.watchWidth).toBe(260);
    plc.setWatchDock("hidden");
    expect(plc.watchDock).toBe("hidden");
    expect(plc.splitView).toBe(false);
    plc.setWatchDock("docked");
    expect(plc.watchDock).toBe("docked");

    plc.setTheme("dark");
    expect(plc.theme).toBe("dark");
    const ws = JSON.parse(backend.state.workspace!);
    expect(ws.theme).toBe("dark");
  });

});
