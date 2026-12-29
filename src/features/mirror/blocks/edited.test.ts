/**
 * Blocks made only with the functions of the editor. The same file is built and run by the
 * simulator (`what_the_editors_make_is_built_and_runs` in src-tauri/src/s7/tests.rs), so what
 * can be drawn here can also run. After a wanted change: npx vitest run edited -u
 */
import { describe, expect, it } from "vitest";
import {
  addPart, addStep, addTransition, connect, editStep, editTransition, emptyBody, emptyNet, INSTRUCTIONS, negate, newPart, openPins, setChoice, setInstance, setOperand,
  type Instruction,
} from "./edit";
import type { MirrorBody, MirrorGraph } from "../../../shared/types/mirror";

const FACE: [string, string, string][] = [
  ["Static", "a", "Bool"], ["Static", "b", "Bool"], ["Static", "q", "Bool"], ["Static", "edge", "Bool"], ["Static", "i", "Int"], ["Static", "j", "Int"], ["Static", "k", "Int"],
  ["Static", "l", "DInt"], ["Static", "r", "Real"], ["Static", "w", "Word"], ["Static", "t", "Time"], ["Static", "tim", "TON_TIME"], ["Static", "cnt", "CTU_INT"],
];
const face = (body: MirrorBody): MirrorBody => ({
  ...body,
  sections: body.sections.map((s) => ({ ...s, members: [...s.members, ...FACE.filter(([n]) => n === s.name).map(([, name, type]) => ({ name, type }))] })),
});

/** Every pin gets something of its type. */
function filled(what: Instruction): MirrorGraph {
  let g: MirrorGraph = addPart({ parts: [], wires: [] }, newPart({ parts: [], wires: [] }, what));
  const id = g.parts[0]!.id;
  const type = (key: string) => what.choices?.find(([k]) => k === key)?.[1] ?? "Int";
  const of: Record<string, string> = { Int: "#i", DInt: "#l", Real: "#r", Word: "#w", Time: "#t" };
  const value = (pin: string, out: boolean): string => {
    if (pin === "operand") return what.name === "Contact" ? "#a" : "#q";
    if (pin === "bit") return "#edge";
    if (pin === "label") return "END";
    if (["PT", "ET"].includes(pin)) return pin === "PT" ? "T#1s" : "#t";
    if (["PV", "CV"].includes(pin)) return pin === "PV" ? "3" : "#k";
    if (pin === "n") return "2";
    if (["en", "in"].includes(pin) && (pin === "en" || !what.ins.includes("en"))) return "#a";
    if (/^(IN|CU|CD|R|LD|s|s1|r|r1)$/.test(pin)) return "#a";
    if (/^(q|Q)$/.test(pin) || (out && what.group === "Porównania") || (out && what.group === "Logika")) return "#q";
    if (what.name === "Move") return out ? "#j" : "#i";
    if (what.name === "Norm_X" && !out) return { min: "0", max: "100" }[pin] ?? "#i";
    if (what.name === "Scale_X" && !out) return { min: "0.0", max: "1.0" }[pin] ?? "#r";
    return of[out ? type(what.choices?.some(([k]) => k === "DestType") ? "DestType" : "SrcType") : type("SrcType")]!;
  };
  for (const pin of what.card ? ["in1", "in2"] : what.ins) g = setOperand(g, id, pin, value(pin, false));
  for (const pin of what.outs) if (pin !== "eno") g = setOperand(g, id, pin, value(pin, true));
  return what.instance ? setInstance(g, id, what.name.startsWith("CT") ? "#cnt" : "#tim") : g;
}

/** a AND NOT b, 100 ms later in q; i + 5 in j; the calls are wires, not operands. */
function drawn(): MirrorGraph[] {
  const pick = (name: string) => INSTRUCTIONS().find((i) => i.name === name)!;
  let g: MirrorGraph = { parts: [], wires: [] };
  const put = (name: string) => {
    const part = newPart(g, pick(name));
    g = addPart(g, part);
    return part.id;
  };
  const [gate, timer, coil] = [put("A"), put("TON"), put("Coil")];
  g = negate(setOperand(setOperand(g, gate, "in1", "#a"), gate, "in2", "#b"), gate, "in2");
  g = setInstance(setOperand(connect(g, gate, "out", timer, "IN"), timer, "PT", "T#100ms"), timer, "#tim");
  g = setOperand(connect(g, timer, "Q", coil, "in"), coil, "operand", "#q");
  const first = g;
  g = { parts: [], wires: [] };
  const [contact, add] = [put("Contact"), put("Add")];
  g = connect(connect(setOperand(g, contact, "operand", "#a"), 0, "", contact, "in"), contact, "out", add, "en");
  g = setChoice(setOperand(setOperand(setOperand(g, add, "in1", "#i"), add, "in2", "5"), add, "out", "#j"), add, "SrcType", "Int");
  return [first, g];
}

function sequence(): MirrorBody {
  let b = face(addStep(emptyBody("FB", "GRAPH")));
  b = addTransition(addTransition(b, 1, 2), 2, 1);
  b = editStep(editStep(b, 1, { actions: [["N", "#a"]] }), 2, { actions: [["N", "#b"], ["S1 N", "#i := #i + 1;"]] });
  const when = (n: number, operand: string) => {
    const graph = b.sequence!.transitions.find((t) => t.number === n)!.graph!;
    b = editTransition(b, n, { graph: setOperand(graph, graph.parts[0]!.id, "in", operand) });
  };
  when(1, "#q");
  when(2, '"D".back');
  return b;
}

describe("blocks for the simulator", () => {
  it("are the ones the simulator is tested with", async () => {
    const boxes = INSTRUCTIONS().filter((i) => i.name !== "Return").map((what) => {
      const graph = filled(what);
      expect(openPins(graph), what.name).toEqual([]);
      const net = { ...emptyNet(what.only ?? "FBD"), title: what.name, graph };
      return what.name === "CTD" ? { ...net, graph: { ...graph, parts: graph.parts.map((p) => ({ ...p, instance: "#down" })) } } : net;
    });
    const all = face(emptyBody("FB", "FBD"));
    all.sections.find((s) => s.name === "Static")!.members.push({ name: "down", type: "CTD_INT" }, { name: "keep", type: "TONR_TIME" });
    const [fbd, lad] = drawn();
    const text = (language: string, code: string) => ({ ...face(emptyBody("FB", language)), networks: [{ ...emptyNet(language), text: code }] });
    const blocks = {
      Boxes: { ...all, networks: [...boxes.map((n) => (n.title === "TONR" ? { ...n, graph: { ...n.graph, parts: n.graph.parts.map((p) => ({ ...p, instance: "#keep" })) } } : n)), { ...emptyNet("FBD"), graph: { parts: [], wires: [], labels: ["END"] } }] },
      Drawn: { ...face(emptyBody("FB", "FBD")), networks: [{ ...emptyNet("FBD"), graph: fbd }, { ...emptyNet("LAD"), graph: lad }] },
      Scl: text("SCL", "IF #a THEN\n    #j := #i * 2;\nEND_IF;"),
      Stl: text("STL", "      L     #i\n      L     3\n      +I\n      T     #j\n      A     #a\n      =     #q"),
      Seq: sequence(),
    };
    await expect(`${JSON.stringify(blocks, null, 1)}\n`).toMatchFileSnapshot("./edited.blocks.json");
  });
});
