import { beforeEach, describe, expect, it, vi } from "vitest";
import { formats, FORMATS } from "./formats.svelte";
import { plc } from "./plc.svelte";

const saved = () => plc.mainProgram.program.metadata?.[FORMATS];
beforeEach(() => {
  vi.spyOn(plc, "persistWorkspace").mockResolvedValue(undefined as never);
  plc.programs = plc.programs.map((p) => ({ ...p, program: { ...p.program, metadata: {} } }));
});

describe("the format of a variable", () => {
  it("is saved in the project", () => {
    formats.set('"DB".Speed', "hex");
    expect(formats.show("255", "Int", '"db".speed')).toBe("16#00FF");
    expect(JSON.stringify(plc.buildProjectFile())).toContain(FORMATS);
    formats.set('"DB".Speed', undefined);
    expect(saved()).toBeUndefined();
  });
  it("belongs to one block when the variable is local", () => {
    formats.set("#x", "bin", "Motor");
    expect(formats.of("#x", "Motor")).toBe("bin");
    expect(formats.of("#x", "Pump")).toBeUndefined();
  });
  it("offers the value in every format", () => {
    const at = { clientX: 1, clientY: 2, preventDefault() {}, stopPropagation() {}, currentTarget: { getBoundingClientRect: () => ({ left: 0, bottom: 0 }) } } as unknown as MouseEvent;
    formats.ask(at, "10", "Int", "%MW2");
    const items = formats.menu!.sections[0]!.items;
    expect(items.map((i) => i.label.split(": ")[1])).toEqual(["10", "10", "16#000A", "2#0000_0000_0000_1010"]);
    items[2]!.run();
    expect(formats.of("%MW2")).toBe("hex");
    formats.menu = null;
    formats.ask(at, "TRUE", "Bool", "%M0.0");
    expect(formats.menu).toBeNull();
  });
  it("survives a damaged text", () => {
    plc.programs = plc.programs.map((p) => ({ ...p, program: { ...p.program, metadata: { [FORMATS]: "{" } } }));
    expect(formats.of("a")).toBeUndefined();
  });
});
