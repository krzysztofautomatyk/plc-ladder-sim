import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { MirrorBody, MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { lintGraph } from "./lint";

const graph = (parts: MirrorPart[], wires: MirrorGraph["wires"], labels?: string[]): MirrorGraph => ({ parts, wires, ...(labels ? { labels } : {}) });
const ids = (g: MirrorGraph, ladder = true) => lintGraph(g, ladder).map((f) => f.id);
const contact = (id: number, operand: string): MirrorPart => ({ id, name: "Contact", reads: { operand } });
const coil = (id: number): MirrorPart => ({ id, name: "Coil", writes: { operand: ["#q"] } });

describe("the rules of TIA Portal for a network", () => {
  it("takes a plain rung", () => {
    expect(ids(graph([contact(1, "#a"), coil(2)], [[0, "", 1, "in"], [1, "out", 2, "in"]]))).toEqual([]);
  });
  it("wants a variable at a contact", () => {
    expect(ids(graph([contact(1, "TRUE"), coil(2)], [[0, "", 1, "in"], [1, "out", 2, "in"]]))).toEqual([1]);
    expect(ids(graph([{ id: 1, name: "A", card: 2, reads: { in1: "#a", in2: "false" } }, coil(2)], [[1, "out", 2, "in"]]), false)).toEqual([1]);
  });
  it("wants a coil or a box at the end", () => {
    expect(ids(graph([contact(1, "#a")], [[0, "", 1, "in"]]))).toEqual([1]);
    expect(ids(graph([{ id: 1, name: "Eq", reads: { in1: "#i", in2: "1" } }], []), false)).toEqual([1]);
  });
  it("wants logic in front of an edge and of JMPN", () => {
    const edge: MirrorPart = { id: 1, name: "PBox", reads: { bit: "#m" } };
    expect(ids(graph([edge, coil(2)], [[0, "", 1, "in"], [1, "out", 2, "in"]]))).toEqual([1]);
    expect(ids(graph([contact(3, "#a"), edge, coil(2)], [[0, "", 3, "in"], [3, "out", 1, "in"], [1, "out", 2, "in"]]))).toEqual([]);
    expect(ids(graph([{ id: 1, name: "JumpNot", reads: { label: "L1" } }], [[0, "", 1, "in"]]))).toEqual([1]);
  });
  it("takes one jump and one label", () => {
    const jump = (id: number): MirrorPart => ({ id, name: "Jump", reads: { label: "L1" } });
    expect(ids(graph([jump(1), jump(2)], [[0, "", 1, "in"], [0, "", 2, "in"]], ["L1", "L2"]))).toEqual([2, 0]);
  });
  it("finds nothing in the example", () => {
    const example = JSON.parse(readFileSync("src-tauri/src/s7/example/packing_line.json", "utf8")) as unknown;
    let seen = 0;
    const look = (x: unknown): void => {
      if (Array.isArray(x)) return x.forEach(look);
      if (!x || typeof x !== "object") return;
      for (const n of (x as MirrorBody).networks ?? []) {
        if (!n.graph?.parts?.length) continue;
        seen += 1;
        expect(lintGraph(n.graph, n.language.endsWith("LAD")), n.title).toEqual([]);
      }
      Object.values(x).forEach(look);
    };
    look(example);
    expect(seen).toBeGreaterThan(0);
  });
});
