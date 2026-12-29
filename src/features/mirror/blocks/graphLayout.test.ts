import { describe, expect, it } from "vitest";
import { layoutGraph, type Placed } from "./graphLayout";
import type { MirrorGraph } from "../../../shared/types/mirror";

const box = (boxes: Placed[], id: number) => boxes.find((b) => b.id === id)!;
const pin = (b: Placed, side: "left" | "right", name: string) => b.y + b[side].find((p) => p.name === name)!.y;

/** `(a & /b) >= c` into a call and a coil. */
const GRAPH: MirrorGraph = {
  parts: [
    { id: 1, name: "A", card: 2, negated: ["in2"], reads: { in1: "#a", in2: "#b" } },
    { id: 2, name: "O", card: 3, reads: { in3: '"DB".c' } },
    { id: 3, name: "Coil", reads: { operand: "#q" } },
    {
      id: 4,
      name: "Silnik",
      call: "FB",
      instance: '"Silnik_DB"',
      pins: [["On", "Input", "Bool"], ["Czas", "Input", "Time"], ["Run", "Output", "Bool"]],
      writes: { Run: ['"Q1"'] },
    },
    { id: 5, name: "Eq", choices: [["SrcType", "Int"]], reads: { in1: "#x", in2: "5" } },
  ],
  wires: [[1, "out", 2, "in1"], [5, "out", 2, "in2"], [2, "out", 3, "in"], [2, "out", 4, "On"]],
};

it("draws the open outputs of a timer and of a call on the right", () => {
  const { boxes } = layoutGraph({ parts: [
    { id: 21, name: "TON", open: ["IN", "PT", "Q", "ET"] },
    { id: 22, name: "F", call: "FC", pins: [["done", "Output", "Bool"], ["go", "Input", "Bool"]], open: ["done", "go"] },
  ], wires: [] }, false);
  expect(boxes.map((b) => b.right.map((p) => p.name))).toEqual([["Q", "ET"], ["eno", "done"]]);
});

describe("a network of FBD", () => {
  const plan = layoutGraph(GRAPH);

  it("runs from left to right, with the first input level with its source", () => {
    const [and, or, coil, call] = [1, 2, 3, 4].map((id) => box(plan.boxes, id)) as [Placed, Placed, Placed, Placed];
    expect(and.x + and.width).toBeLessThan(or.x);
    expect(or.x + or.width).toBeLessThan(Math.min(coil.x, call.x));
    expect(pin(and, "right", "out")).toBe(pin(or, "left", "in1"));
  });

  it("does not put boxes on each other, and all wires end at their pins", () => {
    for (const a of plan.boxes) {
      for (const b of plan.boxes) {
        if (a === b) continue;
        const apart = a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
        expect(apart, `${a.id} and ${b.id}`).toBe(true);
      }
    }
    expect(plan.wires).toHaveLength(GRAPH.wires.length);
    const call = box(plan.boxes, 4);
    expect(plan.wires.at(-1)!.points.at(-1)).toEqual([call.x, pin(call, "left", "On")]);
  });

  it("has the signs and names of TIA Portal", () => {
    expect(plan.boxes.map((b) => b.title)).toEqual(["&", ">=1", "=", "Silnik", "=="]);
    expect(box(plan.boxes, 5).note).toBe("Int");
    expect(box(plan.boxes, 3).above.map((a) => a.text)).toEqual(["#q"]);
    const call = box(plan.boxes, 4);
    expect(call.above.map((a) => a.text)).toEqual(['"Silnik_DB"']);
    // A pin that nothing is connected to is still a part of the call.
    expect(call.left.map((p) => p.label)).toEqual(["EN", "On", "Czas"]);
    expect(call.right.map((p) => [p.label, p.text])).toEqual([["ENO", ""], ["Run", '"Q1"']]);
    expect(box(plan.boxes, 1).left.map((p) => p.negated)).toEqual([false, true]);
  });

  it("ends also when the wires make a loop, and when it is empty", () => {
    const loop = layoutGraph({ parts: [{ id: 1, name: "O" }, { id: 2, name: "A" }], wires: [[1, "out", 2, "in1"], [2, "out", 1, "in1"]] });
    expect(loop.boxes.every((b) => Number.isFinite(b.x + b.y))).toBe(true);
    expect(layoutGraph({ parts: [], wires: [] }).boxes).toEqual([]);
  });
});

it("a network of LAD starts at the rail and has contacts and coils", () => {
  const plan = layoutGraph(
    {
      parts: [
        { id: 1, name: "Contact", negated: ["operand"], reads: { operand: "#stop" } },
        { id: 2, name: "SCoil", reads: { operand: "#run" } },
      ],
      wires: [[0, "", 1, "in"], [1, "out", 2, "in"]],
    },
    true,
  );
  expect(plan.boxes.map((b) => [b.shape, b.title])).toEqual([["contact", "/"], ["coil", "S"]]);
  expect(plan.wires[0]!.points[0]![0]).toBe(8);
});
