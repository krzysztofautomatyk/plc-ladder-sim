/** Changes of an imported block, all without side effects: what goes in stays as it was. */
import type { S7Note } from "../sim7/types";
import type { MirrorBody, MirrorGraph, MirrorIndex, MirrorItem, MirrorMember, MirrorNet, MirrorPart, MirrorSequence } from "./types";

/** A block as the editor hands it over; without an id it is a new one. */
export interface BlockDraft {
  id: number | null;
  cpu: number;
  kind: string;
  name: string;
  group: string;
  class: string;
  number: number;
  language: string;
  body: MirrorBody;
}

export interface EditedBlock {
  archived: { id: string; mirror: MirrorIndex };
  item: number;
  /** What the simulator does not understand in the block. */
  notes: S7Note[];
}

// ---------------------------------------------------------------------------
// Instructions of LAD and FBD
// ---------------------------------------------------------------------------

export interface Instruction {
  name: string;
  title: string;
  group: string;
  /** Pins as they are written: the first of each side takes the current. */
  ins: string[];
  outs: string[];
  choices?: [string, string][];
  /** It needs an instance above it. */
  instance?: boolean;
  /** Only in this language. */
  only?: "LAD" | "FBD";
  card?: number;
}

const compare = (name: string, title: string): Instruction => ({ name, title, group: "Porównania", ins: ["in1", "in2"], outs: ["out"], choices: [["SrcType", "Int"]] });
const math = (name: string, title: string): Instruction => ({ name, title, group: "Matematyka", ins: ["en", "in1", "in2"], outs: ["eno", "out"], choices: [["SrcType", "Int"]] });
const timer = (name: string): Instruction => ({ name, title: name, group: "Timery i liczniki", ins: ["IN", "PT"], outs: ["Q", "ET"], choices: [["time_type", "Time"]], instance: true });

export const INSTRUCTIONS: Instruction[] = [
  { name: "A", title: "& (AND)", group: "Logika", ins: [], outs: ["out"], card: 2, only: "FBD" },
  { name: "O", title: ">=1 (OR)", group: "Logika", ins: [], outs: ["out"], card: 2 },
  { name: "X", title: "X (XOR)", group: "Logika", ins: [], outs: ["out"], card: 2, only: "FBD" },
  { name: "Contact", title: "Styk", group: "Logika", ins: ["in", "operand"], outs: ["out"], only: "LAD" },
  { name: "Not", title: "NOT", group: "Logika", ins: ["in"], outs: ["out"], only: "LAD" },
  { name: "Coil", title: "= (cewka)", group: "Logika", ins: ["in", "operand"], outs: [] },
  { name: "SCoil", title: "S (ustaw)", group: "Logika", ins: ["in", "operand"], outs: [] },
  { name: "RCoil", title: "R (kasuj)", group: "Logika", ins: ["in", "operand"], outs: [] },
  { name: "Sr", title: "SR", group: "Logika", ins: ["s", "r1", "operand"], outs: ["q"] },
  { name: "Rs", title: "RS", group: "Logika", ins: ["r", "s1", "operand"], outs: ["q"] },
  { name: "PBox", title: "P_TRIG", group: "Logika", ins: ["in", "bit"], outs: ["out"] },
  { name: "NBox", title: "N_TRIG", group: "Logika", ins: ["in", "bit"], outs: ["out"] },
  timer("TON"),
  timer("TOF"),
  timer("TP"),
  { name: "TONR", title: "TONR", group: "Timery i liczniki", ins: ["IN", "R", "PT"], outs: ["Q", "ET"], choices: [["time_type", "Time"]], instance: true },
  { name: "CTU", title: "CTU", group: "Timery i liczniki", ins: ["CU", "R", "PV"], outs: ["Q", "CV"], choices: [["value_type", "Int"]], instance: true },
  { name: "CTD", title: "CTD", group: "Timery i liczniki", ins: ["CD", "LD", "PV"], outs: ["Q", "CV"], choices: [["value_type", "Int"]], instance: true },
  compare("Eq", "=="),
  compare("Ne", "<>"),
  compare("Gt", ">"),
  compare("Ge", ">="),
  compare("Lt", "<"),
  compare("Le", "<="),
  { name: "Move", title: "MOVE", group: "Przesyłanie", ins: ["en", "in"], outs: ["eno", "out1"] },
  { name: "Convert", title: "CONV", group: "Przesyłanie", ins: ["en", "in"], outs: ["eno", "out"], choices: [["SrcType", "Int"], ["DestType", "DInt"]] },
  math("Add", "ADD"),
  math("Sub", "SUB"),
  math("Mul", "MUL"),
  math("Div", "DIV"),
  math("Mod", "MOD"),
  { name: "Abs", title: "ABS", group: "Matematyka", ins: ["en", "in"], outs: ["eno", "out"], choices: [["SrcType", "Int"]] },
  { name: "Round", title: "ROUND", group: "Matematyka", ins: ["en", "in"], outs: ["eno", "out"], choices: [["SrcType", "Real"], ["DestType", "DInt"]] },
  { name: "Norm_X", title: "NORM_X", group: "Matematyka", ins: ["en", "min", "value", "max"], outs: ["eno", "out"], choices: [["SrcType", "Int"], ["DestType", "Real"]] },
  { name: "Scale_X", title: "SCALE_X", group: "Matematyka", ins: ["en", "min", "value", "max"], outs: ["eno", "out"], choices: [["SrcType", "Real"], ["DestType", "Int"]] },
  { name: "And", title: "AND (słowo)", group: "Słowa", ins: ["en", "in1", "in2"], outs: ["eno", "out"], choices: [["SrcType", "Word"]] },
  { name: "Or", title: "OR (słowo)", group: "Słowa", ins: ["en", "in1", "in2"], outs: ["eno", "out"], choices: [["SrcType", "Word"]] },
  { name: "Shl", title: "SHL", group: "Słowa", ins: ["en", "in", "n"], outs: ["eno", "out"], choices: [["SrcType", "Word"]] },
  { name: "Shr", title: "SHR", group: "Słowa", ins: ["en", "in", "n"], outs: ["eno", "out"], choices: [["SrcType", "Word"]] },
  { name: "Jump", title: "JMP", group: "Sterowanie", ins: ["in", "label"], outs: [] },
  { name: "Return", title: "RET", group: "Sterowanie", ins: ["in"], outs: [] },
];

/** The pins at the operands above a box and not at its side. */
export const ABOVE = ["operand", "bit"];
const isOut = (part: MirrorPart, pin: string) => {
  const known = INSTRUCTIONS.find((i) => i.name === part.name);
  if (known) return known.outs.includes(pin) || /^out\d*$/.test(pin);
  const section = part.pins?.find(([n]) => n === pin)?.[1];
  return section === "Output" || section === "Return" || /^(eno|q|out\d*|ret_val)$/i.test(pin);
};
export const isOutput = isOut;

const nextId = (graph: MirrorGraph) => Math.max(20, ...graph.parts.map((p) => p.id)) + 1;
const without = <T>(record: Record<string, T> | undefined, key: string): Record<string, T> => {
  const { [key]: _, ...rest } = record ?? {};
  return rest;
};
const change = (graph: MirrorGraph, id: number, work: (part: MirrorPart) => MirrorPart): MirrorGraph => ({
  ...graph,
  parts: graph.parts.map((p) => (p.id === id ? work(p) : p)),
});

export function newPart(graph: MirrorGraph, what: Instruction): MirrorPart {
  const pins = [...what.ins, ...what.outs].filter((p) => p !== "eno");
  return { id: nextId(graph), name: what.name, card: what.card, choices: what.choices?.map((c) => [...c]), open: pins };
}

/** A box for a block of the project, with the pins of its interface. */
export function callPart(graph: MirrorGraph, item: MirrorItem): MirrorPart {
  const pins = (item.body?.sections ?? [])
    .filter((s) => ["Input", "Output", "InOut", "Return"].includes(s.name))
    .flatMap((s) => s.members.filter((m) => m.type !== "Void").map((m): [string, string, string] => [m.name, s.name, m.type]));
  return { id: nextId(graph), name: item.name, call: item.class, pins, open: ["en"] };
}

export const addPart = (graph: MirrorGraph, part: MirrorPart): MirrorGraph => ({ ...graph, parts: [...graph.parts, part] });

export const removePart = (graph: MirrorGraph, id: number): MirrorGraph => ({
  ...graph,
  parts: graph.parts.filter((p) => p.id !== id),
  wires: graph.wires.filter(([from, , to]) => from !== id && to !== id),
});

/** Writes an operand to a pin; an empty one leaves the pin open. A wire there goes away. */
export function setOperand(graph: MirrorGraph, id: number, pin: string, text: string): MirrorGraph {
  const value = text.trim();
  const part = graph.parts.find((p) => p.id === id);
  if (!part) return graph;
  if (isOut(part, pin)) {
    const list = value.split(",").map((t) => t.trim()).filter(Boolean);
    return change(graph, id, (p) => ({
      ...p,
      writes: list.length ? { ...p.writes, [pin]: list } : without(p.writes, pin),
      open: list.length ? p.open?.filter((o) => o !== pin) : [...new Set([...(p.open ?? []), pin])],
    }));
  }
  const cut = value ? { ...graph, wires: graph.wires.filter(([, , to, into]) => to !== id || into !== pin) } : graph;
  return change(cut, id, (p) => ({
    ...p,
    reads: value ? { ...p.reads, [pin]: value } : without(p.reads, pin),
    open: value ? p.open?.filter((o) => o !== pin) : [...new Set([...(p.open ?? []), pin])],
  }));
}

export const operandOf = (part: MirrorPart, pin: string) => part.reads?.[pin] ?? part.writes?.[pin]?.join(", ") ?? "";

export const setInstance = (graph: MirrorGraph, id: number, instance: string) => change(graph, id, (p) => ({ ...p, instance: instance.trim() || undefined }));

export const setChoice = (graph: MirrorGraph, id: number, key: string, value: string) =>
  change(graph, id, (p) => ({ ...p, choices: p.choices?.map((c) => (c[0] === key ? [key, value] : c)) }));

export function negate(graph: MirrorGraph, id: number, pin: string): MirrorGraph {
  return change(graph, id, (p) => {
    const on = p.negated?.includes(pin);
    const negated = on ? p.negated!.filter((n) => n !== pin) : [...(p.negated ?? []), pin];
    return { ...p, negated: negated.length ? negated : undefined };
  });
}

/** One input more or less of a gate. */
export function resize(graph: MirrorGraph, id: number, by: 1 | -1): MirrorGraph {
  const part = graph.parts.find((p) => p.id === id);
  if (!part?.card || part.card + by < 2) return graph;
  const last = `in${part.card}`;
  const smaller = by < 0 ? { ...graph, wires: graph.wires.filter(([, , to, pin]) => to !== id || pin !== last) } : graph;
  return change(smaller, id, (p) => ({ ...p, card: p.card! + by, reads: by < 0 ? without(p.reads, last) : p.reads, negated: by < 0 ? p.negated?.filter((n) => n !== last) : p.negated }));
}

/** Whether the current of `to` already goes through `from`: a wire back would be a loop. */
function feeds(graph: MirrorGraph, from: number, to: number): boolean {
  const seen = new Set<number>();
  const look = (id: number): boolean => {
    if (id === to) return true;
    if (seen.has(id)) return false;
    seen.add(id);
    return graph.wires.some(([a, , b]) => a === id && look(b));
  };
  return look(from);
}

/** A wire from an output to an input; part 0 is the power rail. */
export function connect(graph: MirrorGraph, from: number, out: string, to: number, into: string): MirrorGraph {
  if (from === to || (from !== 0 && feeds(graph, to, from))) return graph;
  const wires = graph.wires.filter(([, , b, pin]) => b !== to || pin !== into);
  const cleared = change({ ...graph, wires: [...wires, [from, out, to, into]] }, to, (p) => ({
    ...p,
    reads: without(p.reads, into),
    open: p.open?.filter((o) => o !== into),
  }));
  return change(cleared, from, (p) => ({ ...p, open: p.open?.filter((o) => o !== out) }));
}

export const cut = (graph: MirrorGraph, to: number, into: string): MirrorGraph =>
  change({ ...graph, wires: graph.wires.filter(([, , b, pin]) => b !== to || pin !== into) }, to, (p) => ({ ...p, open: [...new Set([...(p.open ?? []), into])] }));

/** Puts a new box in front of an input; what was there goes to the first input of the box. */
export function insertBefore(graph: MirrorGraph, part: MirrorPart, to: number, into: string): MirrorGraph {
  const known = INSTRUCTIONS.find((i) => i.name === part.name);
  const first = part.card ? "in1" : (known?.ins[0] ?? "en");
  const out = known?.outs.find((o) => o !== "eno") && !known.outs.includes("eno") ? known.outs[0]! : "eno";
  const target = graph.parts.find((p) => p.id === to);
  const wire = graph.wires.find(([, , b, pin]) => b === to && pin === into);
  const operand = target?.reads?.[into];
  let next = addPart(graph, part);
  if (wire) next = connect(next, wire[0], wire[1], part.id, first);
  else if (operand) next = setOperand(next, part.id, first, operand);
  return connect(next, part.id, out, to, into);
}

/** What the simulator could not work out: an input without anything, and so on. */
export function openPins(graph: MirrorGraph): { part: number; pin: string }[] {
  return graph.parts.flatMap((p) => {
    const known = INSTRUCTIONS.find((i) => i.name === p.name);
    const needed = p.card ? Array.from({ length: p.card }, (_, i) => `in${i + 1}`) : (known?.ins ?? []).filter((n) => !["en", "in", "IN", "pre"].includes(n));
    return needed
      .filter((pin) => !operandOf(p, pin) && !graph.wires.some(([, , to, into]) => to === p.id && into === pin))
      .map((pin) => ({ part: p.id, pin }));
  });
}

// ---------------------------------------------------------------------------
// Networks, members and sequences
// ---------------------------------------------------------------------------

export const emptyNet = (language: string): MirrorNet => {
  const text = language === "SCL" || language === "STL";
  return { title: "", comment: "", language, ...(text ? { text: "" } : { graph: { parts: [], wires: [] } }) };
};

export function moveNet(nets: MirrorNet[], at: number, by: 1 | -1): MirrorNet[] {
  const to = at + by;
  if (to < 0 || to >= nets.length) return nets;
  const next = [...nets];
  [next[at], next[to]] = [next[to]!, next[at]!];
  return next;
}

const member = (name: string, type: string): MirrorMember => ({ name, type });

export function emptyBody(kind: string, language: string, of = ""): MirrorBody {
  const base: MirrorBody = { title: "", comment: "", facts: { MemoryLayout: "Optimized" }, sections: [], networks: [] };
  const section = (name: string, members: MirrorMember[] = []) => ({ name, members });
  if (kind === "DB") return of ? { ...base, facts: { InstanceOfName: of } } : { ...base, sections: [section("Static")] };
  if (kind === "UDT") return { ...base, facts: {}, sections: [section("None")] };
  const faces: Record<string, string[]> = {
    OB: ["Input", "Temp", "Constant"],
    FC: ["Input", "Output", "InOut", "Temp", "Constant"],
    FB: ["Input", "Output", "InOut", "Static", "Temp", "Constant"],
  };
  const sections = (faces[kind] ?? []).map((n) => section(n));
  if (kind === "FC") sections.push(section("Return", [member("Ret_Val", "Void")]));
  const facts = kind === "OB" ? { ...base.facts, SecondaryType: "ProgramCycle" } : base.facts;
  if (language !== "GRAPH") return { ...base, facts, sections, networks: [emptyNet(language)] };
  const input = ["OFF_SQ", "INIT_SQ", "ACK_EF", "S_PREV", "S_NEXT", "SW_AUTO", "SW_TAP", "SW_TOP", "SW_MAN"].map((n) => member(n, "Bool"));
  input.push(member("S_SEL", "Int"), member("S_ON", "Bool"), member("S_OFF", "Bool"), member("T_PUSH", "Bool"));
  const output = [member("S_NO", "Int"), ...["S_MORE", "S_ACTIVE", "ERR_FLT", "AUTO_ON", "TAP_ON", "TOP_ON", "MAN_ON"].map((n) => member(n, "Bool"))];
  const face = sections.map((s) => (s.name === "Input" ? { ...s, members: input } : s.name === "Output" ? { ...s, members: output } : s));
  const body = { ...base, facts, sections: face, networks: [emptyNet("GRAPH")], sequence: { steps: [], transitions: [], links: [] } };
  body.networks[0] = { title: "", comment: "", language: "GRAPH" };
  return addStep({ ...body, sequence: { steps: [], transitions: [], links: [] } });
}

const condition = (coil: string): MirrorGraph => ({ parts: [{ id: 21, name: coil, open: ["in"] }], wires: [] });

/** Steps and transitions have a place each in the instance. */
function withPlaces(body: MirrorBody, sequence: MirrorSequence): MirrorBody {
  const steps = sequence.steps.map((s) => member(s.name, "G7_StepPlus"));
  const ways = sequence.transitions.map((t) => member(t.name, "G7_TransitionPlus"));
  const own = (m: MirrorMember) => /^G7_(Step|Transition)/.test(m.type);
  return {
    ...body,
    sequence,
    sections: body.sections.map((s) => (s.name === "Static" ? { ...s, members: [...s.members.filter((m) => !own(m)), ...ways, ...steps] } : s)),
  };
}

export function addStep(body: MirrorBody): MirrorBody {
  const q = body.sequence ?? { steps: [], transitions: [], links: [] };
  const number = Math.max(0, ...q.steps.map((s) => s.number)) + 1;
  const step = { number, name: `Step${number}`, init: !q.steps.length, actions: [] as [string, string][], conditions: [["Supervision", condition("SvCoil")], ["Interlock", condition("IlCoil")]] as [string, MirrorGraph][] };
  return withPlaces(body, { ...q, steps: [...q.steps, step] });
}

export function removeStep(body: MirrorBody, number: number): MirrorBody {
  const q = body.sequence!;
  const key = `S${number}`;
  return withPlaces(body, { ...q, steps: q.steps.filter((s) => s.number !== number), links: straight(q).filter(([a, b]) => a !== key && b !== key) });
}

export function editStep(body: MirrorBody, number: number, more: Partial<MirrorSequence["steps"][number]>): MirrorBody {
  const q = body.sequence!;
  return withPlaces(body, { ...q, steps: q.steps.map((s) => (s.number === number ? { ...s, ...more } : more.init ? { ...s, init: false } : s)) });
}

export function addTransition(body: MirrorBody, from: number, to: number): MirrorBody {
  const q = body.sequence!;
  const number = Math.max(0, ...q.transitions.map((t) => t.number)) + 1;
  const t = { number, name: `Trans${number}`, language: "FBD", graph: condition("TrCoil") };
  return withPlaces(body, { ...q, transitions: [...q.transitions, t], links: [...straight(q), [`S${from}`, `T${number}`], [`T${number}`, `S${to}`]] });
}

export function removeTransition(body: MirrorBody, number: number): MirrorBody {
  const q = body.sequence!;
  const key = `T${number}`;
  return withPlaces(body, { ...q, transitions: q.transitions.filter((t) => t.number !== number), links: straight(q).filter(([a, b]) => a !== key && b !== key) });
}

export function editTransition(body: MirrorBody, number: number, more: Partial<MirrorSequence["transitions"][number]>): MirrorBody {
  const q = body.sequence!;
  return withPlaces(body, { ...q, transitions: q.transitions.map((t) => (t.number === number ? { ...t, ...more } : t)) });
}

/** The steps on both sides of a transition, through the branches between. */
export function sidesOf(q: MirrorSequence, number: number): { from: number[]; to: number[] } {
  const look = (key: string, forward: boolean, seen = new Set<string>()): number[] =>
    q.links.flatMap(([a, b]) => {
      const [here, there] = forward ? [a, b] : [b, a];
      if (here !== key || seen.has(there)) return [];
      seen.add(there);
      if (there.startsWith("B")) return look(there, forward, seen);
      return there.startsWith("S") ? [Number(there.slice(1))] : [];
    });
  return { from: look(`T${number}`, false), to: look(`T${number}`, true) };
}

/** The same ways without branches between: steps and transitions name each other. */
function straight(q: MirrorSequence): [string, string][] {
  return q.transitions.flatMap((t) => {
    const { from, to } = sidesOf(q, t.number);
    return [...from.map((s): [string, string] => [`S${s}`, `T${t.number}`]), ...to.map((s): [string, string] => [`T${t.number}`, `S${s}`])];
  });
}

export function setSides(body: MirrorBody, number: number, from: number[], to: number[]): MirrorBody {
  const q = body.sequence!;
  const key = `T${number}`;
  const rest = straight(q).filter(([a, b]) => a !== key && b !== key);
  const own = [...from.map((s): [string, string] => [`S${s}`, key]), ...to.map((s): [string, string] => [key, `S${s}`])];
  return withPlaces(body, { ...q, links: [...rest, ...own] });
}

// ---------------------------------------------------------------------------
// Sources for TIA Portal
// ---------------------------------------------------------------------------

/** Whether TIA Portal can read the block as an external source. */
export const hasSource = (item: { class?: string; kind: string }, body: MirrorBody) =>
  item.kind === "type" || !!item.class?.endsWith("DB") || (!body.sequence && body.networks.length > 0 && body.networks.every((n) => n.language === "SCL"));

function members(list: MirrorMember[], depth: number): string {
  const pad = "   ".repeat(depth);
  return list
    .map((m) => {
      const name = /^[A-Za-z_]\w*$/.test(m.name) ? m.name : `"${m.name}"`;
      const note = m.comment ? `   // ${m.comment.replace(/\s+/g, " ")}` : "";
      if (m.members?.length && /struct$/i.test(m.type)) return `${pad}${name} : ${m.type}${note}\n${members(m.members, depth + 1)}${pad}END_STRUCT;\n`;
      return `${pad}${name} : ${m.type}${m.start ? ` := ${m.start}` : ""};${note}\n`;
    })
    .join("");
}

/** An external source: `.scl` for blocks and data blocks, `.udt` for a data type. */
export function sourceOf(item: { name: string; kind: string; class?: string }, body: MirrorBody): { name: string; text: string } {
  const section = (name: string) => body.sections.find((s) => s.name === name)?.members ?? [];
  const layout = `{ S7_Optimized_Access := '${body.facts.MemoryLayout === "Standard" ? "FALSE" : "TRUE"}' }`;
  const bom = "\ufeff";
  if (item.kind === "type") return { name: `${item.name}.udt`, text: `${bom}TYPE "${item.name}"\nVERSION : 0.1\n   STRUCT\n${members(section("None"), 2)}   END_STRUCT;\n\nEND_TYPE\n` };
  if (item.class?.endsWith("DB")) {
    const of = body.facts.InstanceOfName;
    const inside = of ? `"${of}"\n` : `   STRUCT\n${members(section("Static"), 2)}   END_STRUCT;\n`;
    return { name: `${item.name}.db`, text: `${bom}DATA_BLOCK "${item.name}"\n${layout}\nVERSION : 0.1\nNON_RETAIN\n${inside}\nBEGIN\n\nEND_DATA_BLOCK\n` };
  }
  const word = { OB: "ORGANIZATION_BLOCK", FB: "FUNCTION_BLOCK", FC: "FUNCTION" }[item.class ?? ""] ?? "FUNCTION";
  const back = section("Return")[0]?.type ?? "Void";
  const parts: [string, string][] = [["Input", "VAR_INPUT"], ["Output", "VAR_OUTPUT"], ["InOut", "VAR_IN_OUT"], ["Static", "VAR"], ["Temp", "VAR_TEMP"], ["Constant", "VAR CONSTANT"]];
  const face = parts.filter(([n]) => section(n).length).map(([n, w]) => `   ${w}\n${members(section(n), 2)}   END_VAR\n\n`);
  const code = body.networks.map((n) => n.text ?? "").join("\n");
  return { name: `${item.name}.scl`, text: `${bom}${word} "${item.name}"${word === "FUNCTION" ? ` : ${back}` : ""}\n${layout}\nVERSION : 0.1\n${face.join("")}\nBEGIN\n${code}\nEND_${word}\n` };
}
