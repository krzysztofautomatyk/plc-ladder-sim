import { describe, expect, it } from "vitest";
import type { PlcSymbol } from "./types";
import {
  clampColumnWidth,
  createDefaultWatchTables,
  createWatchTable,
  normalizeWatchTables,
  parseProjectFile,
  resizeWidths,
  resolveWatchAddress,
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

  it("resizes widths for 2/4/6/8 columns and clamps them", () => {
    const widths = resizeWidths([260], 6);
    expect(widths).toHaveLength(6);
    expect(widths[0]).toBe(260);
    expect(widths[1]).toBe(230);
    expect(clampColumnWidth(20)).toBe(120);
    expect(clampColumnWidth(5000)).toBe(720);
    expect(clampColumnWidth(Number.NaN)).toBe(230);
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
});
