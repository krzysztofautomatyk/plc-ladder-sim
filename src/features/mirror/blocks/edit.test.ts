import { describe, expect, it } from "vitest";
import {
  addPart, addStep, addTransition, callPart, connect, cut, editStep, emptyBody, emptyNet, hasSource, insertBefore, INSTRUCTIONS, moveNet, negate, newPart, openPins,
  operandOf, removePart, removeStep, removeTransition, resize, setInstance, setOperand, setSides, sidesOf, sourceOf,
} from "./edit";
import { layoutGraph } from "./graphLayout";
import type { MirrorGraph } from "../../../shared/types/mirror";

const blank: MirrorGraph = { parts: [], wires: [] };
const what = (name: string) => INSTRUCTIONS().find((i) => i.name === name)!;
const add = (graph: MirrorGraph, name: string) => addPart(graph, newPart(graph, what(name)));

describe("networks", () => {
  it("builds a gate with a coil", () => {
    let g = add(add(blank, "A"), "Coil");
    const [gate, coil] = g.parts.map((p) => p.id) as [number, number];
    g = connect(setOperand(setOperand(setOperand(g, gate, "in1", '"Start"'), gate, "in2", "#ok"), coil, "operand", '"Motor"'), gate, "out", coil, "in");
    expect(g.wires).toEqual([[gate, "out", coil, "in"]]);
    expect(openPins(g)).toEqual([]);
    expect(negate(g, gate, "in2").parts[0]!.negated).toEqual(["in2"]);
    expect(negate(negate(g, gate, "in2"), gate, "in2").parts[0]!.negated).toBeUndefined();
    expect(layoutGraph(g, false).boxes).toHaveLength(2);
    expect(blank.parts).toHaveLength(0);
  });

  it("lets a wire and an operand take each other's place", () => {
    let g = add(add(blank, "A"), "Coil");
    const [gate, coil] = g.parts.map((p) => p.id) as [number, number];
    g = setOperand(connect(g, gate, "out", coil, "in"), coil, "in", "#x");
    expect(g.wires).toEqual([]);
    g = connect(g, gate, "out", coil, "in");
    expect(operandOf(g.parts[1]!, "in")).toBe("");
    expect(cut(g, coil, "in").parts[1]!.open).toContain("in");
  });

  it("refuses a loop", () => {
    const g = add(add(blank, "A"), "O");
    const [a, o] = g.parts.map((p) => p.id) as [number, number];
    const one = connect(g, a, "out", o, "in1");
    expect(connect(one, o, "out", a, "in1")).toBe(one);
    expect(connect(one, a, "out", a, "in1")).toBe(one);
  });

  it("puts a box in front of an input and keeps what was there", () => {
    let g = add(blank, "Coil");
    const coil = g.parts[0]!.id;
    g = setOperand(g, coil, "in", "#go");
    const gate = newPart(g, what("A"));
    g = insertBefore(g, gate, coil, "in");
    expect(operandOf(g.parts.find((p) => p.id === gate.id)!, "in1")).toBe("#go");
    expect(g.wires).toEqual([[gate.id, "out", coil, "in"]]);
  });

  it("changes the number of inputs and removes with the wires", () => {
    let g = add(add(blank, "A"), "O");
    const [a, o] = g.parts.map((p) => p.id) as [number, number];
    g = connect(resize(g, a, 1), o, "out", a, "in3");
    expect(g.parts[0]!.card).toBe(3);
    expect(resize(g, a, -1).wires).toEqual([]);
    expect(resize(resize(g, a, -1), a, -1).parts[0]!.card).toBe(2);
    expect(removePart(g, o).wires).toEqual([]);
  });

  it("writes outputs and instances, and calls blocks", () => {
    let g = add(blank, "TON");
    const id = g.parts[0]!.id;
    g = setInstance(setOperand(g, id, "Q", "#a, #b"), id, "#timer");
    expect(g.parts[0]!.writes).toEqual({ Q: ["#a", "#b"] });
    expect(g.parts[0]!.instance).toBe("#timer");
    const body = emptyBody("FC", "SCL");
    body.sections.find((s) => s.name === "Input")!.members.push({ name: "x", type: "Int" });
    expect(callPart(g, { id: 1, kind: "block", name: "F", group: "", number: 1, class: "FC", body }).pins).toEqual([["x", "Input", "Int"]]);
  });

  it("moves networks", () => {
    const nets = ["a", "b"].map((title) => ({ ...emptyNet("SCL"), title }));
    expect(moveNet(nets, 0, 1).map((n) => n.title)).toEqual(["b", "a"]);
    expect(moveNet(nets, 0, -1)).toBe(nets);
  });
});

describe("sequences", () => {
  it("keeps steps, transitions and their places together", () => {
    let b = addStep(emptyBody("FB", "GRAPH"));
    b = addTransition(addTransition(b, 1, 2), 2, 1);
    expect(b.sequence!.steps.map((s) => [s.number, s.init])).toEqual([[1, true], [2, false]]);
    expect(sidesOf(b.sequence!, 1)).toEqual({ from: [1], to: [2] });
    expect(b.sections.find((s) => s.name === "Static")!.members.map((m) => m.name).sort()).toEqual(["Step1", "Step2", "Trans1", "Trans2"]);
    expect(editStep(b, 2, { init: true }).sequence!.steps.filter((s) => s.init)).toHaveLength(1);
    expect(sidesOf(setSides(b, 1, [1, 2], [2]).sequence!, 1)).toEqual({ from: [1, 2], to: [2] });
    expect(removeTransition(b, 1).sequence!.links).toEqual([["S2", "T2"], ["T2", "S1"]]);
    expect(removeStep(b, 2).sequence!.links.flat()).not.toContain("S2");
  });

  it("looks through branches", () => {
    const q = { steps: [], transitions: [], links: [["S1", "B1"], ["B1", "T1"], ["T1", "B2"], ["B2", "S2"], ["B2", "S3"]] as [string, string][] };
    expect(sidesOf(q, 1)).toEqual({ from: [1], to: [2, 3] });
  });
});

describe("sources", () => {
  it("writes SCL, a data block and a data type", () => {
    const f = emptyBody("FC", "SCL");
    f.sections.find((s) => s.name === "Input")!.members.push({ name: "a", type: "Int", start: "5" });
    f.networks[0]!.text = "#x := 1;";
    const scl = sourceOf({ name: "F", kind: "block", class: "FC" }, f);
    expect(scl.name).toBe("F.scl");
    expect(scl.text).toContain('FUNCTION "F" : Void');
    expect(scl.text).toContain("a : Int := 5;");
    expect(hasSource({ kind: "block", class: "FC" }, f)).toBe(true);
    expect(hasSource({ kind: "block", class: "FB" }, emptyBody("FB", "FBD"))).toBe(false);
    expect(sourceOf({ name: "D", kind: "block", class: "InstanceDB" }, emptyBody("DB", "", "M")).text).toContain('"M"\n');
    expect(sourceOf({ name: "U", kind: "type" }, emptyBody("UDT", "")).text).toContain('TYPE "U"');
  });
});
