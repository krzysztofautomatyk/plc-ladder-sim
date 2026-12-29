/** Saving and restoring the whole project (program, tags, map, allocation, seeds, watch tables). */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  LadderProgram,
  MemoryConfig,
  MemorySnapshot,
  ModbusMapSnapshot,
  PlcSymbol,
  ProjectFile,
  SimStatus,
} from "../types";
import { defaultWatchColors, parseProjectFile, watchTablesContent } from "../project/watchTables";

const backend = vi.hoisted(() => {
  const state = {
    saved: null as string | null,
    program: null as LadderProgram | null,
    symbols: [] as PlcSymbol[],
    map: { entries: [], identity_fallback: true, write_protect_mode: "strict" } as ModbusMapSnapshot,
    config: { inputs: 128, outputs: 128, markers: 1024, data16: 1024, data32: 0, internal16: 1024, timers: 64, counters: 64 } as MemoryConfig,
    seeds: [] as { call: string; args: unknown[] }[],
  };
  return { state };
});

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => {
  const ok = <T>(data: T) => ({ ok: true, data });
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
  const memory = (): MemorySnapshot => ({
    coils: Array(16).fill(false),
    discrete_inputs: Array(32).fill(false),
    holding_registers: Array(64).fill(0),
    input_registers: Array(16).fill(0),
    memory_bits: Array(32).fill(false),
    memory_words: Array(16).fill(0),
    timer_et: Array(8).fill(0),
    timer_q: Array(8).fill(false),
    counter_cv: Array(8).fill(0),
    counter_q: Array(8).fill(false),
    run_state: "stop",
    scan_count: 0,
    last_scan_us: 0,
    cycle_ms: 20,
    program_hash: "",
    program_version: "",
    fault_code: 0,
    fault_message: "",
  });
  const info = (name: string) => ok({ name, version: "1.0.0", hash: "hash", instruction_count: 1 });
  return {
    api: {
      getStatus: vi.fn(async () => ok(status())),
      getMemory: vi.fn(async () => ok(memory())),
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
      getMemoryConfig: vi.fn(async () => {
        const limits = { inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256 };
        return ok({ config: backend.state.config, limits, register_pool: 4096 });
      }),
      setMemoryConfig: vi.fn(async (config: MemoryConfig) => {
        backend.state.config = config;
        const limits = { inputs: 4096, outputs: 4096, markers: 4096, data16: 4096, data32: 2048, internal16: 4096, timers: 256, counters: 256 };
        return ok({ config, limits, register_pool: 4096 });
      }),
      updateProgram: vi.fn(async (program: LadderProgram) => {
        backend.state.program = program;
        return info(program.name);
      }),
      checkProgram: vi.fn(async () => ok(null)),
      resetMemory: vi.fn(async () => ok(memory())),
      setHolding: vi.fn(async (index: number, value: number) => {
        backend.state.seeds.push({ call: "setHolding", args: [index, value] });
        return ok(value);
      }),
      setDiscrete: vi.fn(async (index: number, value: boolean) => {
        backend.state.seeds.push({ call: "setDiscrete", args: [index, value] });
        return ok(value);
      }),
      setMemoryBit: vi.fn(async (index: number, value: boolean) => {
        backend.state.seeds.push({ call: "setMemoryBit", args: [index, value] });
        return ok(value);
      }),
      setMemoryWord: vi.fn(async (index: number, value: number) => {
        backend.state.seeds.push({ call: "setMemoryWord", args: [index, value] });
        return ok(value);
      }),
      loadSavedProject: vi.fn(async () => ok(backend.state.saved)),
      saveProject: vi.fn(async (json: string) => {
        backend.state.saved = json;
        return ok("test/project.json");
      }),
    },
    listenScanTick: vi.fn(async () => () => {}),
    listenMemory: vi.fn(async () => () => {}),
    listenFault: vi.fn(async () => () => {}),
  };
});

const program = (name: string): LadderProgram => ({
  name,
  version: "1.0.0",
  description: "test",
  rungs: [
    {
      id: "r0",
      comment: "Start",
      enabled: true,
      or_branches: [],
      elements: [
        { type: "contact_no", id: "c0", address: { area: "discrete", index: 0 } },
        { type: "coil", id: "q0", address: { area: "coil", index: 0 } },
      ],
    },
  ],
  metadata: { author: "test" },
});

const tag: PlcSymbol = {
  id: "t0",
  name: "Start",
  area: "discrete",
  index: 0,
  data_type: "bool",
  comment: "Start button",
  address_display: "I0",
};

function savedDoc(): ProjectFile {
  const now = "2026-12-27T10:00:00.000Z";
  const colors = defaultWatchColors();
  colors[0] = {
    id: "c01",
    name: "Alarm czerwony",
    background: "#aa0000",
    foreground: "#ffff00",
  };
  return {
    schema: "plc-ladder-sim-project",
    version: 1,
    savedAt: now,
    name: "Saved_AI_Program",
    program: program("Saved_AI_Program"),
    tags: [tag],
    modbusMap: {
      entries: [
        {
          id: "m0",
          enabled: true,
          mapping_type: "direct",
          symbol_name: "Start",
          plc_area: "discrete",
          plc_start: 0,
          plc_bit_offset: 0,
          modbus_table: "discrete",
          modbus_start: 0,
          length: 1,
          is_write_protected: true,
          comment: "Start input",
        },
      ],
      identity_fallback: false,
      write_protect_mode: "strict",
    },
    memoryConfig: { inputs: 64, outputs: 64, markers: 256, data16: 256, data32: 0, internal16: 128, timers: 16, counters: 16 },
    seeds: [
      { area: "holding", index: 20, value: 5 },
      { area: "discrete", index: 1, value: 1 },
    ],
    watchTables: [
      {
        id: "wt_a",
        name: "Moja tabela",
        columns: 2,
        columnWidths: [310, 420],
        colors,
        sections: [
          {
            id: "ws_a",
            name: "Sterowanie",
            items: [
              { id: "wi_a", address: "I0", access: "ro", colorId: "c01", colorWhen: "off" },
              { id: "wi_b", address: "R20", access: "rw", colorId: null, colorWhen: "on" },
            ],
          },
        ],
      },
    ],
    activeWatchTableId: "wt_a",
    layout: { splitView: true, splitRatio: 0.42, watchMode: "work" },
  };
}

async function fresh() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../ipc/api");
  return { plc, api: vi.mocked(api) };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  backend.state.saved = null;
  backend.state.program = null;
  backend.state.symbols = [];
  backend.state.map = { entries: [], identity_fallback: true, write_protect_mode: "strict" };
  backend.state.config = { inputs: 128, outputs: 128, markers: 1024, data16: 1024, data32: 0, internal16: 1024, timers: 64, counters: 64 };
  backend.state.seeds = [];
});

describe("saving a project", () => {
  it("saves program, tags, map, allocation, seeds and watch tables and becomes clean", async () => {
    const { plc, api } = await fresh();
    plc.program = program("Saved_AI_Program");
    plc.symbols = [tag];
    plc.modbusMap = {
      entries: [
        {
          id: "m0",
          enabled: true,
          mapping_type: "direct",
          symbol_name: "Start",
          plc_area: "discrete",
          plc_start: 0,
          plc_bit_offset: 0,
          modbus_table: "discrete",
          modbus_start: 0,
          length: 1,
          is_write_protected: true,
          comment: "Start",
        },
      ],
      identity_fallback: false,
      write_protect_mode: "strict",
    };
    plc.seeds = [{ area: "holding", index: 20, value: 5 }];
    const palette = defaultWatchColors();
    palette[0].name = "Awaria";
    plc.watchTables = [
      {
        id: "wt_a",
        name: "Moja",
        columns: 4,
        columnWidths: [210, 220, 230, 240],
        colors: palette,
        sections: [
          {
            id: "ws_a",
            name: "S1",
            items: [{ id: "wi_a", address: "I0", access: "ro", colorId: "c01", colorWhen: "on" }],
          },
        ],
      },
    ];
    plc.selectedWatchTableId = "wt_a";
    plc.splitView = true;
    plc.splitRatio = 0.37;
    plc.watchMode = "work";
    expect(plc.watchDirty).toBe(true);

    expect(await plc.saveProject()).toBeNull();

    expect(api.saveProject).toHaveBeenCalledOnce();
    const json = api.saveProject.mock.calls[0][0];
    const parsed = parseProjectFile(json);
    expect(parsed.error).toBeUndefined();
    expect(parsed.project?.program.name).toBe("Saved_AI_Program");
    expect(parsed.project?.tags[0].name).toBe("Start");
    expect(parsed.project?.modbusMap.entries).toHaveLength(1);
    expect(parsed.project?.memoryConfig.markers).toBe(1024);
    expect(parsed.project?.seeds).toEqual([{ area: "holding", index: 20, value: 5 }]);
    expect(parsed.project?.watchTables[0].columnWidths).toEqual([210, 220, 230, 240]);
    expect(parsed.project?.watchTables[0].colors).toHaveLength(16);
    expect(parsed.project?.watchTables[0].colors?.[0].name).toBe("Awaria");
    expect(parsed.project?.watchTables[0].sections[0].items[0]).toMatchObject({
      address: "I0",
      access: "ro",
      colorId: "c01",
      colorWhen: "on",
    });
    expect(parsed.project?.layout).toEqual({
      splitView: true,
      splitRatio: 0.37,
      watchMode: "work",
    });
    expect(plc.programDirty).toBe(false);
    expect(plc.watchDirty).toBe(false);
    expect(plc.message).toContain("Project saved");
  });

  it("keeps the project dirty when the backend refuses the save", async () => {
    const { plc, api } = await fresh();
    plc.addRung();
    api.saveProject.mockResolvedValueOnce({ ok: false, error: "disk full" });

    expect(await plc.saveProject()).toBe("disk full");
    expect(plc.programDirty).toBe(true);
    expect(plc.message).toContain("disk full");
  });
});

describe("restoring on startup", () => {
  it("loads the saved project instead of the Water Tank template", async () => {
    const { plc, api } = await fresh();
    const doc = savedDoc();
    backend.state.saved = JSON.stringify(doc);

    await plc.init();
    plc.destroy();

    expect(api.updateProgram).toHaveBeenCalledOnce();
    expect(api.updateProgram.mock.calls[0][0].name).toBe("Saved_AI_Program");
    expect(api.loadSavedProject).toHaveBeenCalledOnce();
    expect(api.setMemoryConfig).toHaveBeenCalledWith(doc.memoryConfig);
    expect(api.setSymbols).toHaveBeenCalledWith(doc.tags);
    expect(api.setModbusMap).toHaveBeenCalledWith(doc.modbusMap);
    expect(plc.program.name).toBe("Saved_AI_Program");
    expect(plc.symbols.map((s) => s.name)).toEqual(["Start"]);
    expect(plc.modbusMap.entries).toHaveLength(1);
    expect(plc.memoryConfig.inputs).toBe(64);
    expect(plc.seeds).toEqual(doc.seeds);
    expect(backend.state.seeds.map((s) => s.call)).toEqual(["setHolding", "setDiscrete"]);
    expect(plc.watchTables).toHaveLength(1);
    expect(plc.watchTables[0].name).toBe("Moja tabela");
    expect(plc.watchTables[0].columns).toBe(2);
    expect(plc.watchTables[0].columnWidths).toEqual([310, 420]);
    expect(plc.watchTables[0].colors).toHaveLength(16);
    expect(plc.watchTables[0].colors?.[0]).toMatchObject({
      name: "Alarm czerwony",
      background: "#aa0000",
      foreground: "#ffff00",
    });
    expect(plc.watchTables[0].sections[0].items[0]).toMatchObject({
      access: "ro",
      colorId: "c01",
      colorWhen: "off",
    });
    expect(plc.splitView).toBe(true);
    expect(plc.splitRatio).toBe(0.42);
    expect(plc.watchMode).toBe("work");
    expect(plc.selectedWatchTableId).toBe("wt_a");
    expect(plc.watchDirty).toBe(false);
    expect(plc.savedProjectAt).toBe(doc.savedAt);
    expect(plc.message).toContain("Restored saved project");
  });

  it("imports a project JSON over the current one and keeps watch tables", async () => {
    const { plc, api } = await fresh();
    const doc = savedDoc();
    const changed = { ...doc, program: program("Imported_AI"), name: "Imported_AI" };

    expect(await plc.importProjectJson(JSON.stringify(changed))).toBe(true);

    expect(api.updateProgram.mock.calls.at(-1)?.[0].name).toBe("Imported_AI");
    expect(plc.program.name).toBe("Imported_AI");
    expect(plc.watchTables[0].name).toBe("Moja tabela");
    expect(plc.message).toBe("Imported project: Imported_AI");
  });

  it("refuses invalid project JSON", async () => {
    const { plc } = await fresh();
    expect(await plc.importProjectJson("{\"name\":\"nope\"}")).toBe(false);
    expect(plc.message).toContain("Project not imported");
  });
});

describe("watch / force table editing", () => {
  it("supports 1–10 columns, resizable widths, sections and items", async () => {
    const { plc } = await fresh();
    plc.symbols = [tag];
    const tableId = plc.addWatchTable("Moja");

    plc.setWatchColumns(tableId, 8);
    expect(plc.watchTables.at(-1)?.columns).toBe(8);
    expect(plc.watchTables.at(-1)?.columnWidths).toHaveLength(8);
    plc.setWatchColumns(tableId, 10);
    expect(plc.watchTables.at(-1)?.columns).toBe(10);
    expect(plc.watchTables.at(-1)?.columnWidths).toHaveLength(10);
    plc.setWatchColumns(tableId, 1);
    expect(plc.watchTables.at(-1)?.columns).toBe(1);
    expect(plc.watchTables.at(-1)?.columnWidths).toHaveLength(1);
    plc.setWatchColumns(tableId, 4);
    plc.setWatchColumnWidth(tableId, 1, 333);
    expect(plc.watchTables.at(-1)?.columnWidths[1]).toBe(333);
    plc.setWatchColumnWidth(tableId, 1, 5);
    expect(plc.watchTables.at(-1)?.columnWidths[1]).toBe(120);

    plc.addWatchSection(tableId, "Nowa sekcja");
    const sectionId = plc.watchTables.at(-1)!.sections.at(-1)!.id;
    expect(plc.addWatchItem(tableId, sectionId, "Start")).toBe(true);
    expect(plc.addWatchItem(tableId, sectionId, "I0")).toBe(false); // duplicate
    expect(plc.addWatchItem(tableId, sectionId, "bad address")).toBe(false);
    const table = plc.watchTables.find((t) => t.id === tableId)!;
    expect(table.sections.at(-1)?.items.map((i) => i.address)).toEqual(["I0"]);

    const before = watchTablesContent(plc.watchTables);
    plc.removeWatchItem(tableId, sectionId, table.sections.at(-1)!.items[0].id);
    expect(watchTablesContent(plc.watchTables)).not.toBe(before);
    expect(plc.watchDirty).toBe(true);
  });

  it("adds all tags that are not in the table yet", async () => {
    const { plc } = await fresh();
    plc.symbols = [tag];
    const tableId = plc.addWatchTable("Wszystkie");
    plc.addAllSymbolsToWatchTable(tableId);
    plc.addAllSymbolsToWatchTable(tableId);
    const items = plc.watchTables.find((t) => t.id === tableId)!.sections.flatMap((s) => s.items);
    expect(items.map((i) => i.address)).toEqual(["I0"]);
  });

  it("edits access, per-table palette colours and item/section order", async () => {
    const { plc } = await fresh();
    plc.symbols = [tag];
    const tableId = plc.addWatchTable("Kolory i kolejność");
    const table0 = plc.watchTables.find((t) => t.id === tableId)!;
    const sectionId = table0.sections[0].id;
    expect(table0.colors).toHaveLength(16);
    plc.addWatchItem(tableId, sectionId, "I0");
    plc.addWatchItem(tableId, sectionId, "Q2");
    const table2 = plc.watchTables.find((t) => t.id === tableId)!;
    const item0 = table2.sections[0].items[0];
    const item1 = table2.sections[0].items[1];
    expect(table2.sections[0].items.map((i) => i.address)).toEqual(["I0", "Q2"]);

    plc.setWatchItemAccess(tableId, sectionId, item0.id, "ro");
    plc.setWatchItemColor(tableId, sectionId, item0.id, "c01");
    plc.setWatchItemColorWhen(tableId, sectionId, item0.id, "always");
    plc.setWatchColor(tableId, "c01", { name: "Alarm", background: "#aa0000", foreground: "#ffff00" });
    plc.moveWatchItem(tableId, sectionId, item1.id, -1);
    const table3 = plc.watchTables.find((t) => t.id === tableId)!;
    expect(table3.sections[0].items.map((i) => i.address)).toEqual(["Q2", "I0"]);
    const moved = table3.sections[0].items[1];
    expect(moved).toMatchObject({ access: "ro", colorId: "c01", colorWhen: "always" });
    expect(table3.colors?.[0]).toMatchObject({
      name: "Alarm",
      background: "#aa0000",
      foreground: "#ffff00",
    });

    plc.addWatchSection(tableId, "Druga");
    const section2 = plc.watchTables.find((t) => t.id === tableId)!.sections[1].id;
    plc.moveWatchSection(tableId, section2, -1);
    expect(plc.watchTables.find((t) => t.id === tableId)!.sections[0].id).toBe(section2);

    plc.addWatchColor(tableId);
    expect(plc.watchTables.find((t) => t.id === tableId)!.colors).toHaveLength(17);
    plc.removeWatchColor(tableId, "c01");
    const afterRemove = plc.watchTables.find((t) => t.id === tableId)!;
    expect(afterRemove.colors?.some((c) => c.id === "c01")).toBe(false);
    expect(afterRemove.sections.flatMap((s) => s.items).find((i) => i.id === item0.id)?.colorId).toBeNull();

    plc.setWatchItemWriteMode(tableId, sectionId, item0.id, "hold1");
    expect(
      plc.watchTables
        .find((t) => t.id === tableId)!
        .sections.flatMap((s) => s.items)
        .find((i) => i.id === item0.id)?.writeMode,
    ).toBe("hold1");
    plc.toggleWatchSectionCollapsed(tableId, sectionId);
    expect(
      plc.watchTables.find((t) => t.id === tableId)!.sections.find((s) => s.id === sectionId)
        ?.collapsed,
    ).toBe(true);
    plc.toggleWatchSectionCollapsed(tableId, sectionId);
    expect(
      plc.watchTables.find((t) => t.id === tableId)!.sections.find((s) => s.id === sectionId)
        ?.collapsed,
    ).toBe(false);

    plc.setWatchMode("work");
    expect(plc.watchMode).toBe("work");
    plc.toggleSplitView();
    expect(plc.splitView).toBe(true);
    plc.setSplitRatio(0.9);
    expect(plc.splitRatio).toBe(0.8);
    expect(plc.watchDirty).toBe(true);
  });
});
