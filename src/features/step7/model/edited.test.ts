/**
 * Blocks made only with the functions of the editor. The same file is built and run by the
 * simulator (`what_the_editors_make_is_built_and_runs` in src-tauri/src/s7/tests/scenes.rs), so what
 * can be drawn here can also run. After a wanted change: npx vitest run edited -u
 */
import { describe, expect, it } from "vitest";
import {
  addPart, connect, emptyBody, emptyNet, negate, newPart, openPins, setChoice, setInstance, setOperand,
} from "./edit";
import { edit, insertPair, lead, type Done } from "../sequence/ops";
import { addCoil, insert } from "../ladfbd/ladEdit";
import { INSTRUCTIONS, isContact, pinsOf, pinType, powerIn, powerOut, type Instruction } from "./instructions";
import type { MirrorBody, MirrorGraph } from "../../../shared/types/mirror";

const FACE: [string, string, string][] = [
  ["Static", "a", "Bool"], ["Static", "b", "Bool"], ["Static", "q", "Bool"], ["Static", "edge", "Bool"], ["Static", "i", "Int"], ["Static", "j", "Int"], ["Static", "k", "Int"],
  ["Static", "l", "DInt"], ["Static", "r", "Real"], ["Static", "w", "Word"], ["Static", "t", "Time"], ["Static", "tim", "TON_TIME"],
];
const face = (body: MirrorBody): MirrorBody => ({
  ...body,
  sections: body.sections.map((s) => ({ ...s, members: [...s.members, ...FACE.filter(([n]) => n === s.name).map(([, name, type]) => ({ name, type }))] })),
});

/** Every pin gets something of its type. What only LAD has stands on a rung, with a coil behind it. */
function filled(what: Instruction): MirrorGraph {
  const none: MirrorGraph = { parts: [], wires: [] };
  const part = newPart(none, what);
  let g = what.only === "LAD" ? insert(none, { at: "rung", id: 0 }, [part])! : addPart(none, part);
  const vars: Record<string, string> = { Int: "#i", DInt: "#l", Real: "#r", Word: "#w", Time: "#t", UInt: "2", UDInt: "1", label: "END", "": "#i" };
  const { ins, outs } = pinsOf(part);
  for (const pin of [...ins, ...outs]) {
    if (pin === "eno" || (what.only === "LAD" && [powerIn(part), powerOut(part)].includes(pin))) continue;
    const type = pinType(part, pin);
    const out = outs.includes(pin);
    const value = pin === "bit" ? "#edge" : type === "Bool" ? (out || (pin === "operand" && !isContact(part)) ? "#q" : "#a") : out && vars[type] === "#i" ? "#j" : pin === "PT" ? "T#1s" : (vars[type] ?? "#i");
    g = setOperand(g, part.id, pin, value);
  }
  if (what.instance) g = setInstance(g, part.id, `#my_${what.name}`);
  return what.only === "LAD" ? setOperand(addCoil(g, part.id, newPart(g, INSTRUCTIONS().find((i) => i.name === "Coil")!))!, part.id + 1, "operand", "#q") : g;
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
  const ok = (done: Done): MirrorBody => {
    if ("why" in done) throw new Error(done.why);
    return done.body;
  };
  let b = face(emptyBody("FB", "GRAPH"));
  b = ok(lead(ok(insertPair(b, "T1")), "T2", "S1"));
  b = edit(edit(b, "S1", { actions: [["N", "#a"]] }), "S2", { actions: [["N", "#b"], ["S1 N", "#i := #i + 1;"]] });
  const when = (n: number, operand: string) => {
    const graph = b.sequence!.transitions.find((t) => t.number === n)!.graph!;
    b = edit(b, `T${n}`, { graph: setOperand(graph, graph.parts[0]!.id, "in", operand) });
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
      return { ...emptyNet(what.only ?? "FBD"), title: what.title, graph };
    });
    const all = face(emptyBody("FB", "FBD"));
    all.sections.find((s) => s.name === "Static")!.members.push(...INSTRUCTIONS().filter((i) => i.instance).map((i) => ({ name: `my_${i.name}`, type: i.instance! })));
    const [fbd, lad] = drawn();
    const text = (language: string, code: string) => ({ ...face(emptyBody("FB", language)), networks: [{ ...emptyNet(language), text: code }] });
    const blocks = {
      Boxes: { ...all, networks: [...boxes, { ...emptyNet("FBD"), graph: { parts: [], wires: [], labels: ["END"] } }] },
      Drawn: { ...face(emptyBody("FB", "FBD")), networks: [{ ...emptyNet("FBD"), graph: fbd }, { ...emptyNet("LAD"), graph: lad }] },
      Scl: text("SCL", "IF #a THEN\n    #j := #i * 2;\nEND_IF;"),
      Stl: text("STL", "      L     #i\n      L     3\n      +I\n      T     #j\n      A     #a\n      =     #q"),
      Seq: sequence(),
    };
    await expect(`${JSON.stringify(blocks, null, 1)}\n`).toMatchFileSnapshot("./edited.blocks.json");
  });
});
