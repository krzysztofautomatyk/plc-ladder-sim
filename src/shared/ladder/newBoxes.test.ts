import { describe, expect, it } from "vitest";
import type { LadderElement } from "../types";
import { writesOf } from "./address/addressMap";
import { elementUses } from "./address/addressUsage";
import { fieldsOf, writeFields } from "./elementFields";
import { opsOf } from "./elementHelp";
import { createElement } from "./elements";
import { doublesOf, typeOfField } from "./numberTypes";
import { simulationFields } from "./simulation";

const ctx = {
  symbols: [],
  memory: { inputs: 128, outputs: 128, markers: 128, data16: 128, data32: 0, internal16: 128, timers: 8, counters: 8 },
  instanceOwner: () => null,
};
const box = (kind: "function" | "bistable" | "edge", more: object) => ({ ...createElement(kind), ...more }) as LadderElement;

describe("boxes with three inputs", () => {
  it("have the inputs of what they do", () => {
    const keys = (op: string) => fieldsOf(box("function", { op })).map((f) => `${f.key}:${f.kind}`).join(" ");
    expect(keys("limit")).toBe("a:word b:word c:word dest:word");
    expect(keys("sel")).toBe("a:bit b:word c:word dest:word");
    expect(keys("mux")).toBe("a:word b:word c:word d:word dest:word");
  });

  it("know which numbers take two registers", () => {
    const norm = box("function", { op: "norm_x", data_type: "int", b: { area: "holding", index: 4 }, dest: { area: "holding", index: 10 } });
    expect([typeOfField(norm, "b"), typeOfField(norm, "dest")]).toEqual(["int", "real"]);
    expect(doublesOf(norm).map((d) => d.key)).toEqual(["dest"]);
    expect(writesOf(norm).map((a) => a.index)).toEqual([10, 11]);
    expect(typeOfField(box("function", { op: "mux", data_type: "real" }), "a")).toBe("int");
  });

  it("take what is typed, and say what is missing", () => {
    const sel = box("function", { op: "sel" });
    const good = writeFields(sel, { a: "I3", b: "R1", c: "7", dest: "R2" }, ctx);
    expect(good.errors).toEqual({});
    expect(good.element).toMatchObject({ a: { area: "discrete", index: 3 }, c: { area: "constant", index: 7 } });
    expect(Object.keys(writeFields(sel, { a: "", b: "R1", c: "7", dest: "5" }, ctx).errors)).toEqual(["a", "dest"]);
    const mux = writeFields(box("function", { op: "mux" }), { a: "R0", b: "1", c: "2", d: "", dest: "R2" }, ctx);
    expect(mux.errors).toEqual({});
  });
});

it("a flip-flop writes its bit and reads the other input", () => {
  const sr = box("bistable", { op: "sr" });
  expect(writesOf(sr)).toHaveLength(1);
  expect(elementUses(sr).map((u) => u.role)).toEqual(["SR Q", "SR R1"]);
  expect(simulationFields(sr).map((f) => f.label)).toEqual(["Q", "R1"]);
  expect(elementUses(box("edge", {}))).toEqual([]);
});

it("every choice of a box has a name", () => {
  for (const kind of ["math", "function", "edge", "bistable", "compare"] as const) expect(opsOf(kind).every((o) => o.op && o.sign && o.name), kind).toBe(true);
  expect(opsOf("math")).toHaveLength(14);
});
