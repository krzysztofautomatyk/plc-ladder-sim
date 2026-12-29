/** Changes of an imported block, all without side effects: what goes in stays as it was. */
import { known, needed, pinsOf, powerIn, powerOut, type Instruction } from "./instructions";
import type {
  MirrorBody,
  MirrorGraph,
  MirrorIndex,
  MirrorItem,
  MirrorMember,
  MirrorNet,
  MirrorPart,
} from "../../../shared/types/mirror";
import { begin } from "../sequence/ops";

export type { BlockDraft, EditedBlock } from "../../../shared/types/mirror";

/** The pins at the operands above a box and not at its side. */
export const ABOVE = ["operand", "bit"];
const isOut = (part: MirrorPart, pin: string) => {
  const what = known(part);
  if (what) return what.outs.includes(pin) || /^out\d*$/.test(pin);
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
  const part: MirrorPart = { id: nextId(graph), name: what.name, card: what.card, choices: what.choices?.map((c) => [...c]) };
  if (what.negated) part.negated = [...what.negated];
  const { ins, outs } = pinsOf(part);
  return { ...part, open: [...ins, ...outs].filter((p) => p !== "eno") };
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

/** Another instruction in the same place: operands and wires go to the pins that stand for them. */
export function exchange(graph: MirrorGraph, id: number, what: Instruction): MirrorGraph {
  const part = graph.parts.find((p) => p.id === id);
  if (!part) return graph;
  const fresh = { ...newPart(graph, what), id };
  if (part.card && what.more) fresh.card = part.card;
  const [was, now] = [pinsOf(part), pinsOf(fresh)];
  const [from, to] = [powerIn(part), powerIn(fresh)];
  const move = (pin: string, side: "ins" | "outs"): string => {
    if (side === "ins" && pin === from) return to;
    if (side === "outs" && pin === powerOut(part)) return powerOut(fresh);
    if (now[side].includes(pin)) return pin;
    return now[side][was[side].indexOf(pin)] ?? "";
  };
  const reads = Object.fromEntries(Object.entries(part.reads ?? {}).map(([k, v]) => [move(k, "ins"), v]).filter(([k]) => k));
  const writes = Object.fromEntries(Object.entries(part.writes ?? {}).map(([k, v]): [string, string[]] => [move(k, "outs"), v]).filter(([k]) => k));
  const wires = graph.wires
    .map(([a, out, b, into]): MirrorGraph["wires"][number] => [a, a === id ? move(out, "outs") : out, b, b === id ? move(into, "ins") : into])
    .filter(([a, out, b, into]) => (a !== id || out) && (b !== id || into));
  const used = new Set([...Object.keys(reads), ...Object.keys(writes), ...wires.flatMap(([a, out, b, into]) => [...(a === id ? [out] : []), ...(b === id ? [into] : [])])]);
  const choices = fresh.choices?.map(([k, v]): [string, string] => {
    const old = part.choices?.find(([o]) => o === k)?.[1];
    return [k, old && what.types?.includes(old) ? old : v];
  });
  const negated = [...(what.negated ?? []), ...(part.negated ?? []).filter((n) => n !== "operand").map((n) => move(n, "ins")).filter(Boolean)];
  const open = [...pinsOf(fresh).ins, ...pinsOf(fresh).outs].filter((n) => n !== "eno" && !used.has(n));
  return { ...graph, wires, parts: graph.parts.map((p) => (p.id === id ? { ...fresh, choices, reads, writes, open, negated: negated.length ? negated : undefined, instance: known(part)?.instance && what.instance ? part.instance : undefined } : p)) };
}

/** One input or output more or less, at the end or `pin` itself. */
export function resize(graph: MirrorGraph, id: number, by: 1 | -1, pin?: string): MirrorGraph {
  const part = graph.parts.find((p) => p.id === id);
  if (!part) return graph;
  const what = known(part);
  if (!what?.more) return graph;
  const side = what.more;
  const names = (p: MirrorPart) => pinsOf(p)[side === "in" ? "ins" : "outs"].filter((n) => new RegExp(`^${side}\\d+$`).test(n));
  const card = part.card ?? names(part).length;
  if (card + by < (side === "in" ? 2 : 1)) return graph;
  if (by > 0) return change(graph, id, (p) => ({ ...p, card: card + 1, open: [...(p.open ?? []), `${side}${card + 1}`] }));
  const at = pin ? Number(pin.slice(side.length)) : card;
  // The ones behind it move up.
  const moved = (name: string) => {
    const n = new RegExp(`^${side}(\\d+)$`).exec(name)?.[1];
    if (!n) return name;
    return Number(n) === at ? "" : Number(n) > at ? `${side}${Number(n) - 1}` : name;
  };
  const list = (all: string[] | undefined) => all?.map(moved).filter(Boolean);
  const record = <T>(all: Record<string, T> | undefined) => all && Object.fromEntries(Object.entries(all).map(([k, v]): [string, T] => [moved(k), v]).filter(([k]) => k));
  const wires = graph.wires
    .map(([a, out, b, into]): MirrorGraph["wires"][number] => [a, a === id && side === "out" ? moved(out) : out, b, b === id && side === "in" ? moved(into) : into])
    .filter(([a, out, b, into]) => !((a === id && !out) || (b === id && !into)));
  return change({ ...graph, wires }, id, (p) => ({ ...p, card: card - 1, open: list(p.open), negated: list(p.negated), reads: record(p.reads), writes: record(p.writes) }));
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
  const first = part.card && !part.choices && part.name !== "Move" ? "in1" : powerIn(part);
  const target = graph.parts.find((p) => p.id === to);
  const wire = graph.wires.find(([, , b, pin]) => b === to && pin === into);
  const operand = target?.reads?.[into];
  let next = addPart(graph, part);
  if (wire) next = connect(next, wire[0], wire[1], part.id, first);
  else if (operand) next = setOperand(next, part.id, first, operand);
  return connect(next, part.id, powerOut(part), to, into);
}

/** Pins that must have something and have nothing, in the order of writing. `instance` is one of them. */
export function openPins(graph: MirrorGraph): { part: number; pin: string }[] {
  return graph.parts.flatMap((p) => {
    const { ins, outs } = pinsOf(p);
    const wants = (pin: string) => needed(p, pin) && !operandOf(p, pin) && !graph.wires.some(([a, out, b, into]) => (b === p.id && into === pin) || (a === p.id && out === pin));
    const first = (p.call === "FB" || known(p)?.instance) && !p.instance ? ["instance"] : [];
    const above = ins.filter((n) => ABOVE.includes(n));
    return [...first, ...[...above, ...ins.filter((n) => !ABOVE.includes(n)), ...outs].filter(wants)].map((pin) => ({ part: p.id, pin }));
  });
}

// ---------------------------------------------------------------------------
// Networks, members and sequences
// ---------------------------------------------------------------------------

export const emptyNet = (language: string): MirrorNet => {
  const text = language === "SCL" || language === "STL";
  return { title: "", comment: "", language, ...(text ? { text: "" } : { graph: { parts: [], wires: [] } }) };
};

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
  return begin({ ...base, facts, sections: face, networks: [{ title: "", comment: "", language: "GRAPH" }] });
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
