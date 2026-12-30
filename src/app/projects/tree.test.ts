/** One tree for one project: an S7 program does not stand beside an empty ladder. */
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../shared/ipc/events", async () => ({ onListenFailure: () => {}, ...(await import("../../shared/ipc/api")) }));
vi.mock("../../shared/ipc/api", () => ({
  api: new Proxy({}, { get: () => vi.fn(async () => ({ ok: false, error: "offline" })) }),
  listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn(),
}));
beforeEach(() => vi.resetModules());

async function tree(imported: boolean, drawn: boolean, here = true) {
  const { render } = await import("svelte/server");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { mirror } = await import("../../features/mirror/mirror.svelte");
  const { default: ProjectNavigator } = await import("./ProjectNavigator.svelte");
  plc.controller = "siemens";
  plc.activeProjectId = "p";
  plc.projectName = "Linia";
  plc.symbols = [];
  plc.programs = plc.programs.filter((p) => p.kind === "main");
  const rungs = drawn ? [{ id: "r", comment: "", enabled: true, elements: [], or_branches: [] }] : [];
  plc.mainProgram.program = { ...plc.mainProgram.program, rungs, metadata: imported ? { "tia:mirror": "m" } : {} };
  if (imported && here) {
    const block = { id: 1, kind: "block", name: "Statistics", group: "", class: "FC", number: 1 };
    mirror.index = { name: "TIA", path: "", readAt: "", subnets: [], devices: [], cpus: [{ name: "PLC_1", type: "CPU 1511", order: "", items: [block], messages: [] }] } as never;
  }
  return render(ProjectNavigator).body.replace(/<!--.*?-->/g, "").replace(/<[^>]+>/g, "|");
}

describe("the tree of a project", () => {
  it("of an S7 has one PLC, with Watch and the Modbus map", async () => {
    const text = await tree(true, false);
    expect(text).toContain("S7 · STOP");
    for (const part of ["PLC_1 [CPU 1511]", "Statistics", "Symulacja", "Wizualizacja", "Urządzenia i sieci", "TIA Portal", "GitHub", "Watch / Force", "Modbus"]) expect(text).toContain(part);
    expect(text.match(/Program blocks/g)).toHaveLength(1);
    expect(text).not.toContain("Dodatkowa drabinka");
    expect(text).not.toMatch(/Active Project|Aktywny projekt|Program do symulacji/);
  });
  it("hides nothing that was drawn beside the S7 program", async () => {
    const text = await tree(true, true);
    expect(text).toContain("Dodatkowa drabinka");
    expect(text.match(/Program blocks/g)).toHaveLength(1);
  });
  it("still leads to TIA Portal and GitHub when the data of the import are not on this computer", async () => {
    const text = await tree(true, false, false);
    expect(text).toContain("TIA Portal");
    expect(text).toContain("GitHub");
    expect(text).not.toContain("Process Image");
  });
  it("of a ladder stays as it was", async () => {
    const text = await tree(false, true);
    expect(text).toContain("LAD · STOP");
    expect(text).toContain("Program blocks");
    expect(text).toContain("GitHub");
    expect(text).not.toContain("Dodatkowa drabinka");
  });
});
