/** Project-centric PLC programs: Main calls, cycle/bad-call validation, flattening and migration. */
import { describe, expect, it } from "vitest";
import {
  createMainProgram,
  createUserProgram,
  flattenProjectPrograms,
  migrateLegacyProgram,
  normalizeProgramUnits,
  programsContent,
  stableProjectId,
  validateProgramGraph,
} from "./projectPrograms";
import { parseProjectFile } from "./watchTables";
import { createStarterProjects } from "../samples/sampleProjects";
import type { LadderProgram, ProjectFile } from "../types";

const ladder = (name: string, rungs: number = 1): LadderProgram => ({
  name,
  version: "1.0.0",
  description: "",
  rungs: Array.from({ length: rungs }, (_, i) => ({
    id: `${name}_r${i}`,
    comment: "",
    enabled: true,
    or_branches: [],
    elements: [
      { type: "contact_no", id: `${name}_c${i}`, address: { area: "discrete", index: 0 } },
      { type: "coil", id: `${name}_q${i}`, address: { area: "coil", index: 0 } },
    ],
  })),
  metadata: { [`lbl:${name}_q0`]: "OUT" },
});

describe("project program graph", () => {
  it("migrates a legacy single program into Main → user program", () => {
    const legacy = ladder("Water_Tank", 2);
    const migrated = migrateLegacyProgram(legacy, "Water Tank");
    expect(migrated.programs).toHaveLength(2);
    expect(migrated.programs[0]).toMatchObject({ id: "main", name: "Main", kind: "main" });
    expect(migrated.programs[0].calls).toEqual([migrated.programs[1].id]);
    expect(migrated.programs[1]).toMatchObject({ name: "Water_Tank", kind: "program" });
    expect(validateProgramGraph(migrated.programs).errors).toEqual([]);
  });

  it("detects missing, repeated and cyclic calls including self-calls and Main calls", () => {
    const a = createUserProgram("A", [], { id: "prog_a" });
    const b = createUserProgram("B", [], { id: "prog_b" });
    const main = createMainProgram(["prog_a", "prog_missing"]);
    expect(validateProgramGraph([main, a, b]).errors).toEqual(
      expect.arrayContaining([expect.stringContaining('missing program "prog_missing"')]),
    );

    const dupMain = createMainProgram(["prog_a", "prog_a"]);
    expect(validateProgramGraph([dupMain, a]).errors.join(" ")).toContain("more than once");

    a.calls = ["prog_b"];
    b.calls = ["prog_a"];
    const cycle = validateProgramGraph([createMainProgram(["prog_a"]), a, b]);
    expect(cycle.errors.join(" ")).toContain("Cyclic call");
    expect(cycle.errors.join(" ")).toContain("A");
    expect(cycle.errors.join(" ")).toContain("B");

    a.calls = ["prog_a"];
    expect(validateProgramGraph([createMainProgram(["prog_a"]), a]).errors.join(" ")).toContain(
      "Cyclic call",
    );

    a.calls = ["main"];
    expect(validateProgramGraph([createMainProgram(["prog_a"]), a]).errors.join(" ")).toContain(
      "cannot call Main",
    );
  });

  it("flattens Main and called programs in real execution order with labels and stable IDs", () => {
    const helper = createUserProgram("Helper", ladder("Helper", 1).rungs, { id: "p_helper" });
    const transport = createUserProgram("Transport", ladder("Transport", 2).rungs, {
      id: "p_transport",
      calls: ["p_helper"],
    });
    transport.program.metadata["lbl:Transport_q0"] = "OUT";
    helper.program.metadata["lbl:Helper_q0"] = "OUT";
    const operator = createUserProgram("Operator", ladder("Operator", 1).rungs, { id: "p_operator" });
    const main = createMainProgram(["p_transport", "p_operator"]);
    const flat = flattenProjectPrograms([main, transport, operator, helper], "Line");
    expect(flat.errors).toEqual([]);
    expect(flat.program?.name).toBe("Line");
    expect(flat.program?.rungs.map((r) => r.id)).toEqual([
      "Transport_r0",
      "Transport_r1",
      "Helper_r0",
      "Operator_r0",
    ]);
    expect(flat.rungSource.map((r) => r.programId)).toEqual([
      "p_transport",
      "p_transport",
      "p_helper",
      "p_operator",
    ]);
    expect(flat.program?.metadata["lbl:Transport_q0"]).toBe("OUT");
    expect(flat.program?.metadata["lbl:Helper_q0"]).toBe("OUT");
  });

  it("refuses to flatten an invalid call graph", () => {
    const a = createUserProgram("A", ladder("A").rungs, { id: "a", calls: ["a"] });
    const flat = flattenProjectPrograms([createMainProgram(["a"]), a], "Bad");
    expect(flat.program).toBeNull();
    expect(flat.errors.join(" ")).toContain("Cyclic call");
  });

  it("normalizes saved units and guarantees Main", () => {
    const raw = [{ id: "p1", name: "Only", kind: "program", calls: [], program: ladder("Only") }];
    const normalized = normalizeProgramUnits(raw);
    expect(normalized.mainProgramId).toBe("main");
    expect(normalized.programs.map((p) => p.kind)).toEqual(["main", "program"]);
    expect(normalized.programs[0].calls).toEqual(["p1"]);
  });

  it("flags programs not reachable from Main and keeps single-program identity", () => {
    const used = createUserProgram("Used", ladder("Used").rungs, { id: "p_used" });
    const unused = createUserProgram("Unused", ladder("Unused").rungs, { id: "p_unused" });
    const graph = validateProgramGraph([createMainProgram(["p_used"]), used, unused]);
    expect(graph.errors.join(" ")).toContain('Program "Unused" is not called from Main');
    expect(graph.invalid.has("p_unused")).toBe(true);
    expect(graph.order).toEqual(["main", "p_used"]);

    const single = createUserProgram("Program_1", ladder("Program_1", 2).rungs, {
      id: "p_single",
      description: "single",
    });
    const flat = flattenProjectPrograms([createMainProgram(["p_single"]), single], "Pretty Project");
    expect(flat.errors).toEqual([]);
    expect(flat.program?.name).toBe("Program_1");
    expect(flat.program?.description).toBe("single");
  });

  it("keeps stable project IDs and content ordering", () => {
    expect(stableProjectId("Line", "2026-01-01T00:00:00Z")).toBe(
      stableProjectId("Line", "2026-01-01T00:00:00Z"),
    );
    expect(stableProjectId("Line")).not.toBe(stableProjectId("Other"));
    const unit = createUserProgram("A", ladder("A").rungs);
    const copy = normalizeProgramUnits([createMainProgram([unit.id]), unit]).programs;
    expect(programsContent(copy)).toBe(
      programsContent(normalizeProgramUnits(JSON.parse(JSON.stringify(copy))).programs),
    );
  });
});

describe("starter projects and .plcproj migration", () => {
  it("ships Transport 5 Stations with real Main → Transport/Operator/Auxiliary programs", () => {
    const [transport, demo] = createStarterProjects();
    expect(transport.name).toBe("Transport 5 Stations");
    expect(transport.id).toBeTruthy();
    expect(transport.programs?.map((p) => p.name)).toEqual([
      "Main",
      "Transport",
      "Operator",
      "Auxiliary",
    ]);
    const main = transport.programs?.[0];
    expect(main?.kind).toBe("main");
    expect(main?.calls).toEqual([
      transport.programs?.[1].id,
      transport.programs?.[2].id,
      transport.programs?.[3].id,
    ]);
    expect(transport.watchTables).toHaveLength(2);
    expect(transport.watchTables[0].sections[0].items[0]).toMatchObject({
      tagId: expect.any(String),
    });
    const flat = flattenProjectPrograms(transport.programs ?? [], transport.name);
    expect(flat.errors).toEqual([]);
    expect(flat.program?.rungs.length).toBe(
      (transport.programs ?? []).reduce((n, p) => n + p.program.rungs.length, 0),
    );
    expect(demo.name).toBe("Demo Start Stop");
    expect(demo.programs?.find((p) => p.kind === "main")?.calls.length).toBe(1);
  });

  it("migrates v1 project JSON to v2 with Main and stable ProjectId", () => {
    const legacy = {
      schema: "plc-ladder-sim-project",
      version: 1,
      savedAt: "2026-12-27T10:00:00.000Z",
      name: "Legacy_Line",
      program: ladder("Legacy_Line", 3),
      tags: [],
      modbusMap: { entries: [], identity_fallback: true, write_protect_mode: "strict" },
      memoryConfig: { inputs: 8, outputs: 8, markers: 8, data16: 8, data32: 0, internal16: 8, timers: 1, counters: 1 },
      seeds: [],
    };
    const first = parseProjectFile(JSON.stringify(legacy));
    const second = parseProjectFile(JSON.stringify(legacy));
    expect(first.error).toBeUndefined();
    expect(first.project?.version).toBe(2);
    expect(first.project?.format).toBe("plcproj");
    expect(first.project?.id).toBe(second.project?.id);
    expect(first.project?.programs?.[0].kind).toBe("main");
    expect(first.project?.programs?.[1].name).toBe("Legacy_Line");
    expect(first.project?.programs?.[1].program.rungs).toHaveLength(3);
    expect(first.project?.program.name).toBe("Legacy_Line");
  });

  it("round-trips a v2 project with programs, tagId references and watch layout", () => {
    const [transport] = createStarterProjects();
    const doc: ProjectFile = {
      ...transport,
      layout: {
        splitView: transport.layout?.splitView ?? true,
        splitRatio: transport.layout?.splitRatio ?? 0.55,
        watchMode: transport.layout?.watchMode ?? "work",
        watchDock: "floating",
        watchWidth: 500,
      },
    };
    const parsed = parseProjectFile(JSON.stringify(doc));
    expect(parsed.error).toBeUndefined();
    expect(parsed.project?.id).toBe(doc.id);
    expect(parsed.project?.programs?.map((p) => p.name)).toEqual(
      doc.programs?.map((p) => p.name),
    );
    expect(parsed.project?.watchTables[0].sections[0].items[0].tagId).toBe(
      doc.watchTables[0].sections[0].items[0].tagId,
    );
    expect(parsed.project?.layout?.watchDock).toBe("floating");
    expect(parsed.project?.layout?.watchWidth).toBe(500);
  });
});
