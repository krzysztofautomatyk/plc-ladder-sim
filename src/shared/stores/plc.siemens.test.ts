import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sent = vi.hoisted(() => ({ programs: [] as { rungs: { id: string }[] }[] }));

vi.mock("../lib/api", async (original) => {
  const real = await original<typeof import("../lib/api")>();
  return {
    ...real,
    api: {
      ...real.api,
      updateProgram: vi.fn(async (program) => {
        sent.programs.push(program);
        return { ok: true, data: { name: program.name, version: "1", hash: "h", instruction_count: 1 } };
      }),
      setSymbols: vi.fn(async (symbols) => ({ ok: true, data: { symbols } })),
      saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })),
    },
  };
});

import { lintPrograms } from "../../features/ladder/lib/ladderLint";
import { stationContent, stationWatchTable } from "../lib/siemensStation";
import { formatAddress, parseVarString, setNotation } from "../../features/ladder/lib/addressFormat";
import type { PlcProgramUnit, TiaProject } from "../lib/types";
import { parseProjectFile } from "../lib/watchTables";
import { plc } from "./plc.svelte";

const unit = (id: string, calls: string[] = [], metadata: Record<string, string> = {}): PlcProgramUnit => ({
  id,
  name: id === "main" ? "Main" : id,
  kind: id === "main" ? "main" : "program",
  description: "",
  calls,
  program: {
    name: id,
    version: "1.0.0",
    description: "",
    metadata,
    rungs: ["1", "2"].map((n) => ({
      id: `${id}_${n}`,
      comment: "",
      enabled: true,
      or_branches: [],
      elements: [{ type: "coil", id: `${id}_c${n}`, address: { area: "coil", index: 1 } }],
    })),
  },
});

const fromTia: TiaProject = {
  name: "PLC_1",
  programs: [unit("main", ["a", "b"], { "callat:a": "main_2" }), unit("a"), unit("b"), unit("unused")],
  tags: [{ id: "t", name: "Lampa", area: "coil", index: 1, data_type: "bool", comment: "", address_display: "%Q0.1" }],
  seeds: [],
};

beforeEach(() => {
  sent.programs = [];
});
afterEach(() => setNotation("plc_sim"));

describe("a project for Siemens", () => {
  it("has OB1, an FC, the addresses of Siemens and all of the memory", async () => {
    await plc.newProject("Linia", "siemens");
    expect(plc.controller).toBe("siemens");
    expect(plc.programs.map((p) => p.name)).toEqual(["Main", "FC_1"]);
    expect(formatAddress({ area: "coil", index: 9 })).toBe("%Q1.1");
    expect(plc.memoryConfig.internal16).toBe(4096);
    const saved = parseProjectFile(JSON.stringify(plc.buildProjectFile())).project;
    expect(saved?.controller).toBe("siemens");
  });

  it("starts from the pumping station, with everything to watch", async () => {
    await plc.newProject("Stacja", "siemens", stationContent(), stationWatchTable());
    expect(plc.programs.map((p) => p.name)).toEqual([
      "Main", "Symulacja_zbiornika", "Pomiary", "Sterowanie_pomp", "Alarmy",
    ]);
    expect(plc.programGraphErrors).toEqual([]);
    const ids = new Set(plc.symbols.map((s) => s.id));
    const items = plc.watchTables[0]!.sections.flatMap((s) => s.items);
    expect(items.length).toBeGreaterThan(20);
    expect(items.every((i) => ids.has(i.tagId!) && parseVarString(i.address))).toBe(true);
    expect(lintPrograms(plc.programs, plc.memoryConfig)).toEqual([]);
  });

  it("gives the notation back when a project for the PLC Sim is opened", async () => {
    await plc.newProject("Siemens 2", "siemens");
    await plc.newProject("Zwykly");
    expect(plc.controller).toBe("plc_sim");
    expect(formatAddress({ area: "coil", index: 9 })).toBe("Q9");
    expect(plc.buildProjectFile().controller).toBeUndefined();
    const siemens = plc.projects.find((p) => p.name === "Siemens 2");
    await plc.openProject(siemens!.id!);
    expect(formatAddress({ area: "coil", index: 9 })).toBe("%Q1.1");
  });

  it("runs calls where TIA Portal has them, and no block that nothing calls", async () => {
    await plc.newProject("Z TIA", "siemens", fromTia);
    expect(plc.programGraphErrors).toEqual([]);
    const order = sent.programs.at(-1)!.rungs.map((r) => r.id);
    expect(order).toEqual(["main_1", "a_1", "a_2", "main_2", "b_1", "b_2"]);
  });

  it("keeps the old state when a program from TIA Portal takes its place", async () => {
    await plc.newProject("Praca", "siemens");
    expect(await plc.replaceFromTia(fromTia)).toBeNull();
    expect(plc.projectName).toBe("Praca");
    expect(plc.symbols.map((s) => s.name)).toEqual(["Lampa"]);
    const copy = plc.projects.find((p) => p.name === "Praca (przed TIA)");
    expect(copy?.programs?.map((p) => p.name)).toEqual(["Main", "FC_1"]);
    await plc.newProject("Inny");
    expect(await plc.replaceFromTia(fromTia)).toMatch(/Siemens/);
  });
});
