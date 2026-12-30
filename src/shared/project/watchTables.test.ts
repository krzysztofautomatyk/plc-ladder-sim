import { describe, expect, it } from "vitest";
import type { PlcSymbol } from "../types";
import { normalizeRange } from "./watchRange";
import {
  clampColumnWidth,
  createDefaultWatchTables,
  createWatchTable,
  fitColumnWidths,
  FIT_MIN_COLUMN_WIDTH,
  normalizeWatchTables,
  parseProjectFile,
  resizeWidths,
  resizedColumnWidths,
  resolveWatchAddress,
  WATCH_COLUMN_CHOICES,
  watchTablesContent,
} from "./watchTables";

const tag = (name: string, area: PlcSymbol["area"], index: number, display: string): PlcSymbol => ({
  id: `t_${name}`,
  name,
  area,
  index,
  data_type: area === "holding" || area === "memory_word" || area === "input_reg" ? "word" : "bool",
  comment: "",
  address_display: display,
});

const tags = [
  tag("Start", "discrete", 0, "I0"),
  tag("Motor", "coil", 2, "Q2"),
  tag("Run", "memory_bit", 5, "M5"),
  tag("Count", "holding", 20, "R20"),
];

describe("watch / force table helpers", () => {
  it("groups default tables by area and starts with a section", () => {
    const tables = createDefaultWatchTables(tags);
    expect(tables).toHaveLength(1);
    expect(tables[0].columns).toBe(4);
    expect(tables[0].columnWidths).toHaveLength(4);
    expect(tables[0].sections.map((s) => s.name)).toEqual([
      "Wejścia (I)",
      "Wyjścia (Q)",
      "Markery (M)",
      "Rejestry (R)",
    ]);
    expect(tables[0].sections[0].items[0].address).toBe("I0");
    expect(tables[0].sections[3].items[0].address).toBe("R20");
  });

  it("resolves addresses or tag names to canonical addresses", () => {
    expect(resolveWatchAddress("i0", tags)).toBe("I0");
    expect(resolveWatchAddress("motor", tags)).toBe("Q2");
    expect(resolveWatchAddress("r20", tags)).toBe("R20");
    expect(resolveWatchAddress("nope", tags)).toBeNull();
    expect(resolveWatchAddress("", tags)).toBeNull();
  });

  it("supports 1–10 columns and clamps widths", () => {
    expect(WATCH_COLUMN_CHOICES).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    for (const n of [1, 5, 10] as const) expect(resizeWidths([], n)).toHaveLength(n);
    const widths = resizeWidths([260], 6);
    expect(widths).toHaveLength(6);
    expect(widths[0]).toBe(260);
    expect(widths[1]).toBe(230);
    expect(clampColumnWidth(20)).toBe(120);
    expect(clampColumnWidth(5000)).toBe(720);
    expect(clampColumnWidth(Number.NaN)).toBe(230);
  });

  it("fits column widths to available space, keeping proportions and a readable minimum", () => {
    // Unmeasured container falls back to stored widths.
    expect(fitColumnWidths([210, 260, 230, 240], 0)).toEqual([210, 260, 230, 240]);

    // Wide container: columns grow proportionally and fill the whole width.
    const wide = fitColumnWidths([210, 260, 230, 240], 1200);
    expect(wide.reduce((a, b) => a + b, 0)).toBe(1200);
    expect(wide).toEqual([268, 332, 294, 306]);

    // Narrow docked panel: store's 4×230 shrinks to the available content width.
    const docked = fitColumnWidths([230, 230, 230, 230], 310);
    expect(docked).toEqual([78, 78, 77, 77]);
    expect(FIT_MIN_COLUMN_WIDTH).toBe(72);

    // Weighted columns that would fall under the minimum get the minimum,
    // while the remaining width is shared by the wider columns.
    const mixed = fitColumnWidths([120, 120, 720], 600);
    expect(mixed).toEqual([75, 75, 450]);
    expect(mixed.reduce((a, b) => a + b, 0)).toBe(600);
    const narrowOne = fitColumnWidths([120, 120, 720], 400);
    expect(narrowOne[0]).toBe(72);
    expect(narrowOne[1]).toBe(72);
    expect(narrowOne[2]).toBe(256);
    expect(narrowOne.reduce((a, b) => a + b, 0)).toBe(400);

    // Too many columns for the room: keep readable minimum and let it scroll.
    expect(fitColumnWidths(new Array(10).fill(230), 310)).toEqual(
      new Array(10).fill(FIT_MIN_COLUMN_WIDTH),
    );
  });

  it("drag-resizes one fitted column while others absorb the change", () => {
    const base = [230, 230, 230, 230];
    const next = resizedColumnWidths(base, 800, 0, 100);
    const before = fitColumnWidths(base, 800);
    const after = fitColumnWidths(next, 800);
    expect(before).toEqual([200, 200, 200, 200]);
    expect(after[0]).toBe(300);
    expect(after.reduce((a, b) => a + b, 0)).toBe(800);
    expect(Math.min(...after.slice(1))).toBeGreaterThanOrEqual(FIT_MIN_COLUMN_WIDTH);

    // Single column always fills the available width.
    expect(resizedColumnWidths([230], 800, 0, 100)).toEqual([230]);
  });

  it("normalizes malformed imported tables and content tracks width/items", () => {
    const normalized = normalizeWatchTables([
      {
        name: "Moja",
        columns: 8,
        columnWidths: [300],
        sections: [{ name: "S1", items: [{ address: "I0" }, { address: "" }, null] }],
      },
    ]);
    expect(normalized[0].name).toBe("Moja");
    expect(normalized[0].columns).toBe(8);
    expect(normalized[0].columnWidths).toHaveLength(8);
    expect(normalized[0].columnWidths[0]).toBe(300);
    expect(normalized[0].sections[0].items).toHaveLength(1);

    // 1–10 are valid; 0 and 11 fall back to the default of 4 columns.
    expect(normalizeWatchTables([{ name: "One", columns: 1 }])[0].columns).toBe(1);
    expect(normalizeWatchTables([{ name: "Ten", columns: 10 }])[0].columnWidths).toHaveLength(10);
    expect(normalizeWatchTables([{ name: "Zero", columns: 0 }])[0].columns).toBe(4);
    expect(normalizeWatchTables([{ name: "Eleven", columns: 11 }])[0].columns).toBe(4);

    const table = createWatchTable("T", 4);
    const before = watchTablesContent([table]);
    table.sections[0].items.push({ id: "x", address: "I0" });
    expect(watchTablesContent([table])).not.toBe(before);
  });

  it("gives each table 16 default colours with background and font, and tracks access/colour edits", () => {
    const table = createWatchTable("Kolory", 4);
    expect(table.colors).toHaveLength(16);
    expect(table.colors?.[0].name).toBe("Czerwony");
    expect(table.colors?.[0].background).toBe("#c62828");
    expect(table.colors?.[0].foreground).toBe("#ffffff");
    expect(new Set(table.colors?.map((c) => c.background)).size).toBe(16);

    const before = watchTablesContent([table]);
    table.sections[0].items.push({
      id: "i",
      address: "I0",
      access: "ro",
      colorId: "c01",
      colorWhen: "on",
    });
    const withItem = watchTablesContent([table]);
    expect(withItem).not.toBe(before);
    expect(withItem).toContain('"access":"ro"');
    expect(withItem).toContain('"colorId":"c01"');
    expect(withItem).toContain('"background":"#c62828"');

    table.sections[0].items[0].access = "rw";
    expect(watchTablesContent([table])).not.toBe(withItem);
  });

  it("normalizes old items to read/write and gives missing palettes 16 colours", () => {
    const tables = normalizeWatchTables([
      {
        name: "Stara",
        columns: 2,
        columnWidths: [300, 300],
        sections: [{ name: "S", items: [{ address: "I0" }] }],
      },
    ]);
    expect(tables[0].colors).toHaveLength(16);
    expect(tables[0].sections[0].items[0].access).toBe("rw");
    expect(tables[0].sections[0].items[0].colorId).toBeNull();
    expect(tables[0].sections[0].items[0].colorWhen).toBe("on");
    expect(tables[0].sections[0].items[0].writeMode).toBe("toggle");
    expect(tables[0].sections[0].collapsed).toBe(false);
  });

  it("normalizes write modes and collapsed sections and tracks them in content", () => {
    const tables = normalizeWatchTables([
      {
        name: "Tryby",
        columns: 4,
        sections: [
          {
            name: "S1",
            collapsed: true,
            items: [
              { address: "I0", access: "rw", writeMode: "hold1" },
              { address: "I1", access: "rw", writeMode: "hold0" },
            ],
          },
        ],
      },
    ]);
    expect(tables[0].sections[0].collapsed).toBe(true);
    expect(tables[0].sections[0].items.map((i) => i.writeMode)).toEqual(["hold1", "hold0"]);
    const content = watchTablesContent(tables);
    expect(content).toContain('"collapsed":true');
    expect(content).toContain('"writeMode":"hold1"');
    tables[0].sections[0].collapsed = false;
    expect(watchTablesContent(tables)).not.toBe(content);
  });

  it("parses layout (split view and ratio) with safe defaults", () => {
    const base = {
      program: { name: "P", version: "1", description: "", rungs: [], metadata: {} },
      tags: [],
      modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
    };
    const withLayout = parseProjectFile(
      JSON.stringify({ ...base, layout: { splitView: true, splitRatio: 0.4 } }),
    );
    expect(withLayout.project?.layout).toEqual({
      splitView: true,
      splitRatio: 0.4,
      watchMode: "edit",
    });
    const without = parseProjectFile(JSON.stringify(base));
    expect(without.project?.layout).toEqual({
      splitView: false,
      splitRatio: 0.55,
      watchMode: "edit",
    });
    const work = parseProjectFile(
      JSON.stringify({ ...base, layout: { splitView: true, splitRatio: 0.4, watchMode: "work" } }),
    );
    expect(work.project?.layout?.watchMode).toBe("work");
    const extreme = parseProjectFile(
      JSON.stringify({ ...base, layout: { splitView: true, splitRatio: 9 } }),
    );
    expect(extreme.project?.layout?.splitRatio).toBe(0.8);
  });

  it("creates default Watch tables with stable tag references and backfills migrated items", () => {
    const defaultTables = createDefaultWatchTables(tags);
    const items = defaultTables[0].sections.flatMap((s) => s.items);
    expect(items.length).toBeGreaterThan(0);
    expect(items.every((i) => typeof i.tagId === "string" && i.tagId.length > 0)).toBe(true);

    const legacy = {
      schema: "plc-ladder-sim-project",
      version: 1,
      savedAt: "2026-12-27T10:00:00.000Z",
      name: "P",
      program: { name: "P", version: "1.0.0", description: "", rungs: [], metadata: {} },
      tags,
      modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
      memoryConfig: { inputs: 8, outputs: 8, markers: 8, data16: 8, data32: 0, internal16: 8, timers: 1, counters: 1 },
      seeds: [],
      watchTables: [
        {
          id: "w1",
          name: "Legacy",
          columns: 4,
          columnWidths: [230, 230, 230, 230],
          sections: [{ id: "s1", name: "S", items: [{ id: "i1", address: "I0" }] }],
        },
      ],
    };
    const parsed = parseProjectFile(JSON.stringify(legacy));
    const tagI0 = tags.find((t) => t.area === "discrete" && t.index === 0)!;
    expect(parsed.project?.watchTables[0].sections[0].items[0].tagId).toBe(tagI0.id);
  });

  it("parses a saved project and fills missing watch tables from tags", () => {
    const project = {
      schema: "plc-ladder-sim-project",
      version: 1,
      savedAt: "2026-12-27T10:00:00.000Z",
      name: "P",
      program: {
        name: "P",
        version: "1.0.0",
        description: "",
        rungs: [],
        metadata: {},
      },
      tags,
      modbusMap: { entries: [], identity_fallback: false, write_protect_mode: "strict" },
      memoryConfig: { inputs: 8, outputs: 8, markers: 8, data16: 8, data32: 0, internal16: 8, timers: 1, counters: 1 },
      seeds: [{ area: "holding", index: 20, value: 7 }],
    };
    const parsed = parseProjectFile(JSON.stringify(project));
    expect(parsed.error).toBeUndefined();
    expect(parsed.project?.program.name).toBe("P");
    expect(parsed.project?.memoryConfig.inputs).toBe(8);
    expect(parsed.project?.seeds).toEqual([{ area: "holding", index: 20, value: 7 }]);
    expect(parsed.project?.watchTables).toHaveLength(1);
    expect(parsed.project?.watchTables[0].sections.length).toBeGreaterThan(0);
    expect(parsed.project?.activeWatchTableId).toBe(parsed.project?.watchTables[0].id);

    expect(parseProjectFile("not json").error).toMatch(/JSON/);
    expect(parseProjectFile(JSON.stringify({ tags })).error).toMatch(/program/);
  });

  it("refuses a project of a newer version instead of losing what it does not know", () => {
    const program = { name: "Nowy", version: "1.0.0", description: "", rungs: [], metadata: {} };
    const base = { name: "Nowy", program, tags, somethingNew: { kept: true } };
    const newer = parseProjectFile(JSON.stringify({ ...base, version: 3 }));
    expect(newer.project).toBeUndefined();
    expect(newer.error).toMatch(/nowszej wersji/);
    for (const version of [1, 2, undefined, "2"]) {
      expect(parseProjectFile(JSON.stringify({ ...base, version })).project?.name).toBe("Nowy");
    }
  });
});

describe("the slider of a register", () => {
  it("is kept with its range, and a wrong range is left out", () => {
    expect(normalizeRange({ slider: true, min: 10, max: 200 })).toEqual({ slider: true, min: 10, max: 200 });
    expect(normalizeRange({ slider: false, min: 0, max: 65535 })).toEqual({});
    expect(normalizeRange({ min: 50, max: 20 })).toEqual({});
    expect(normalizeRange({ min: -1, max: 1e9 })).toEqual({});
    const [table] = normalizeWatchTables([{ id: "t", name: "T", sections: [{ id: "s", name: "S", items: [{ id: "i", address: "R1", slider: true, max: 100 }] }] }]);
    expect(table!.sections[0]!.items[0]).toMatchObject({ slider: true, max: 100 });
    expect(watchTablesContent([table!])).toContain('"max":100');
  });
});
