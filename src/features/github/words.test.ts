import { describe, expect, it } from "vitest";
import { parseProjectFile } from "../../shared/project/watchTables";
import { createStarterProjects } from "../../shared/samples/sampleProjects";
import { explain, repositoryName, subject, summary } from "./words";

const program = (name: string) => ({ area: "program" as const, kind: "changed" as const, name, networks: [] });

describe("words of GitHub", () => {
  it("makes a name of a repository from any name of a project", () => {
    expect(repositoryName("Przepompownia Łódź 2")).toBe("Przepompownia-Lodz-2");
    expect(repositoryName("--.git/../x--")).toBe("git-..-x");
    expect(repositoryName("水")).toBe("plc-project");
    expect(repositoryName("a".repeat(200))).toHaveLength(100);
  });

  it("explains a known problem and shows an unknown one", () => {
    expect(explain("offline")).toContain("internet");
    expect(explain("418 teapot")).toBe("GitHub: 418 teapot");
  });

  it("sums up a version", () => {
    expect(summary([])).toBe("");
    expect(summary([program("A")])).toBe("Program A");
    expect(summary(["A", "B", "C", "D", "E"].map(program))).toBe("Program A, Program B, Program C, i 2 więcej");
    expect(subject({ area: "modbus", name: "modbusMap" })).toBe("Mapa Modbus");
  });
});

/** A project that is only opened must not look changed: what the file leaves out may not change the rest. */
describe("a project that comes back from GitHub", () => {
  it.each(createStarterProjects().map((p) => [p.name, p] as const))("%s is the same", (_, project) => {
    const kept = (text: string) => {
      const { savedAt: _s, layout: _l, activeWatchTableId: _a, program: _p, ...rest } = JSON.parse(text) as Record<string, unknown>;
      return rest;
    };
    const saved = kept(JSON.stringify(parseProjectFile(JSON.stringify(project)).project));
    const opened = parseProjectFile(JSON.stringify(saved)).project;
    expect(kept(JSON.stringify(opened))).toEqual(saved);
  });
});
