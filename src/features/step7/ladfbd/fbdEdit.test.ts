import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { addCoil, addInput, fits, fresh, insert, move, paste, pick, remove } from "./fbdEdit";
import { toFbd, toLad } from "./convert";
import { parse } from "./ladTree";
import { connect, operandOf, setOperand } from "../model/edit";
import type { MirrorBody, MirrorGraph } from "../../../shared/types/mirror";

const blank: MirrorGraph = { parts: [], wires: [] };
/** `=` with the operand #a at its input. */
const coil = setOperand(setOperand({ parts: [fresh(blank, "Coil")], wires: [] }, 21, "in", "#a"), 21, "operand", "#q");
const and = insert(coil, { at: "input", id: 21, pin: "in" }, fresh(coil, "A"))!;
const at = (g: MirrorGraph, id: number) => g.parts.find((p) => p.id === id)!;

describe("function blocks", () => {
  it("puts a gate into a line and keeps the operand", () => {
    expect(operandOf(at(and, 22), "in1")).toBe("#a");
    expect(and.wires).toEqual([[22, "out", 21, "in"]]);
    const or = insert(and, { at: "input", id: 21, pin: "in" }, fresh(and, "O"))!;
    expect(or.wires).toContainEqual([22, "out", 23, "in1"]);
    expect(or.wires).toContainEqual([23, "out", 21, "in"]);
    expect(insert(coil, { at: "input", id: 21, pin: "operand" }, fresh(coil, "A"))).toBeNull();
  });

  it("joins the line again when a gate goes", () => {
    const g = remove(and, [22]);
    expect(operandOf(at(g, 21), "in")).toBe("#a");
    const or = insert(and, { at: "input", id: 21, pin: "in" }, fresh(and, "O"))!;
    expect(remove(or, [23]).wires).toEqual([[22, "out", 21, "in"]]);
  });

  it("gives a gate more inputs, and a signal more results", () => {
    const more = addInput(and, 22)!;
    expect(more.pin).toBe("in3");
    const two = addCoil(and, 21, fresh(and, "Coil"));
    expect(two.wires).toContainEqual([22, "out", 23, "in"]);
    expect(addInput(coil, 21)).toBeNull();
  });

  it("lets lines go only where they fit", () => {
    const g = insert(and, { at: "free", id: 0 }, fresh(and, "Add"))!;
    expect(fits(g, 22, "out", 23, "en")).toBe(true);
    expect(fits(g, 22, "out", 23, "in1")).toBe(false);
    expect(fits(g, 21, "out", 22, "in1")).toBe(false);
  });

  it("copies and moves", () => {
    const { graph, ids } = paste(and, { at: "free", id: 0 }, pick(and, new Set([22])))!;
    expect(ids).toEqual([23]);
    expect(operandOf(at(graph, 23), "in1")).toBe("#a");
    const g = insert(and, { at: "output", id: 22, pin: "out" }, fresh(and, "TON"))!;
    const back = move(g, new Set([23]), { at: "input", id: 21, pin: "in" })!;
    expect(back.wires).toContainEqual([23, "Q", 21, "in"]);
    expect(back.wires).toContainEqual([22, "out", 23, "IN"]);
  });
});

describe("LAD and FBD", () => {
  const all: MirrorBody[] = [];
  const find = (value: unknown) => {
    if (!value || typeof value !== "object") return;
    if (Array.isArray((value as MirrorBody).networks)) all.push(value as MirrorBody);
    Object.values(value).forEach(find);
  };
  find(JSON.parse(readFileSync("src-tauri/src/s7/example/packing_line.json", "utf8")));
  const nets = all.flatMap((b) => b.networks).filter((n) => n.graph?.parts.length);

  it("say the same", () => {
    const g = setOperand(connect(insert(and, { at: "free", id: 0 }, fresh(and, "O"))!, 23, "out", 22, "in2"), 23, "in1", "#b");
    const lad = toLad(setOperand(g, 23, "in2", "#c"));
    expect("graph" in lad && parse(lad.graph)).toBeTruthy();
    const back = toFbd((lad as { graph: MirrorGraph }).graph) as { graph: MirrorGraph };
    expect(back.graph.parts.map((p) => p.name)).toEqual(["O", "A", "Coil"]);
    expect(back.graph.parts.find((p) => p.name === "A")!.reads).toEqual({ in1: "#a" });
  });

  it("go there and back for the networks of the example", () => {
    expect(nets.length).toBeGreaterThan(0);
    for (const net of nets) {
      const fbd = toFbd(net.graph!) as { graph: MirrorGraph };
      const lad = toLad(fbd.graph);
      if ("why" in lad) throw new Error(`${net.title}: ${lad.why}`);
      const names = (g: MirrorGraph) => g.parts.map((p) => `${p.name} ${p.reads?.operand ?? ""}`).sort();
      expect(names(lad.graph), net.title).toEqual(names(net.graph!));
    }
  });
});
