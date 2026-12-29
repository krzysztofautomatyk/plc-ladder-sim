/** Changes of an FBD network the way TIA Portal makes them: a box goes into a line and comes out of it. */
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { addPart, connect, insertBefore, isOutput, newPart, operandOf, resize, setOperand } from "../model/edit";
import { INSTRUCTIONS, isCoil, isGate, pinsOf, pinType, powerIn, powerOut } from "../model/instructions";
import { nextId, renumber, type Spot } from "./ladEdit";

/** The input of a box that a line goes into. */
export const firstIn = (part: MirrorPart) => (isGate(part) ? "in1" : powerIn(part));

const isBool = (part: MirrorPart | undefined, pin: string) => !!part && ["Bool", ""].includes(pinType(part, pin));
const partOf = (graph: MirrorGraph, id: number) => graph.parts.find((p) => p.id === id);

/** Whether a line may go from this output to this input. */
export function fits(graph: MirrorGraph, from: number, out: string, to: number, into: string): boolean {
  const [a, b] = [partOf(graph, from), partOf(graph, to)];
  if (!a || !b || from === to || ["operand", "bit", "label", "instance"].includes(into) || isOutput(b, into) || !isOutput(a, out)) return false;
  const [x, y] = [pinType(a, out), pinType(b, into)];
  return (x === "Bool") === (y === "Bool") || !x || !y ? connect(graph, from, out, to, into) !== graph : false;
}

/** Puts a new part in; null when it may not stand there. */
export function insert(graph: MirrorGraph, spot: Spot, part: MirrorPart): MirrorGraph | null {
  if (spot.at === "input") {
    const target = partOf(graph, spot.id);
    if (!target || ["operand", "bit", "label"].includes(spot.pin) || !isBool(target, spot.pin) || part.name.startsWith("Jump") || part.name === "Return") return null;
    return insertBefore(graph, part, spot.id, spot.pin);
  }
  if (spot.at === "output") {
    const source = partOf(graph, spot.id);
    if (!source || !isBool(source, spot.pin)) return null;
    const next = connect(addPart(graph, part), spot.id, spot.pin, part.id, firstIn(part));
    return next;
  }
  return addPart(graph, part);
}

/** Takes boxes away; what fed the first input of one goes on to what the box fed. */
export function remove(graph: MirrorGraph, gone: Iterable<number>): MirrorGraph {
  let next = graph;
  for (const id of gone) {
    const part = partOf(next, id);
    if (!part) continue;
    const first = firstIn(part);
    const wire = next.wires.find(([, , to, into]) => to === id && into === first);
    const operand = part.reads?.[first];
    const fed = next.wires.filter(([from, out]) => from === id && pinType(part, out) === "Bool");
    const cut: MirrorGraph = { ...next, parts: next.parts.filter((p) => p.id !== id), wires: next.wires.filter(([a, , b]) => a !== id && b !== id) };
    next = next.wires.filter(([from]) => from === id).reduce((g, [, , to, into]) => ({ ...g, parts: g.parts.map((p) => (p.id === to ? { ...p, open: [...new Set([...(p.open ?? []), into])] } : p)) }), cut);
    if (isGate(part) || !isCoil(part)) {
      for (const [, , to, into] of fed) {
        if (wire) next = connect(next, wire[0], wire[1], to, into);
        else if (operand && !part.negated?.includes(first)) next = setOperand(next, to, into, operand);
      }
    }
  }
  return sorted(next);
}

/** Boxes in the order in which they are worked: what feeds a box stands before it. */
export function sorted(graph: MirrorGraph): MirrorGraph {
  const done = new Set<number>();
  const parts: MirrorPart[] = [];
  const at = new Map(graph.parts.map((p) => [p.id, p]));
  const look = (id: number) => {
    if (done.has(id) || !at.has(id)) return;
    done.add(id);
    const own = pinsOf(at.get(id)!).ins;
    const rank = (pin: string) => own.indexOf(pin);
    for (const [from] of graph.wires.filter(([, , to]) => to === id).sort((a, b) => rank(a[3]) - rank(b[3]))) look(from);
    parts.push(at.get(id)!);
  };
  const feeding = new Set(graph.wires.map(([from]) => from));
  for (const p of graph.parts) if (!feeding.has(p.id)) look(p.id);
  for (const p of graph.parts) look(p.id);
  return { ...graph, parts };
}

/** The chosen boxes with the lines between them. */
export const pick = (graph: MirrorGraph, ids: ReadonlySet<number>): MirrorGraph => ({
  parts: graph.parts.filter((p) => ids.has(p.id)).map((p) => {
    const cut = graph.wires.filter(([a, , b]) => b === p.id && !ids.has(a)).map(([, , , into]) => into);
    return cut.length ? { ...p, open: [...(p.open ?? []), ...cut] } : p;
  }),
  wires: graph.wires.filter(([a, , b]) => ids.has(a) && ids.has(b)),
});

/** Copied boxes go in front of an input when they have one end, or stand by themselves. */
export function paste(graph: MirrorGraph, spot: Spot, clip: MirrorGraph): { graph: MirrorGraph; ids: number[] } | null {
  const fresh = renumber(clip, nextId(graph));
  let next: MirrorGraph = { ...graph, parts: [...graph.parts, ...fresh.parts], wires: [...graph.wires, ...fresh.wires] };
  const ends = fresh.parts.filter((p) => !fresh.wires.some(([a]) => a === p.id));
  if (spot.at === "input" && ends.length === 1 && isBool(ends[0], powerOut(ends[0]!)) && !operandOf(partOf(graph, spot.id)!, spot.pin)) next = connect(next, ends[0]!.id, powerOut(ends[0]!), spot.id, spot.pin);
  return { graph: sorted(next), ids: fresh.parts.map((p) => p.id) };
}

/** Moves boxes to another place. */
export function move(graph: MirrorGraph, ids: ReadonlySet<number>, spot: Spot): MirrorGraph | null {
  if (ids.has(spot.id) || (spot.at !== "input" && spot.at !== "output") || ids.size !== 1) return null;
  const part = partOf(graph, [...ids][0]!);
  if (!part) return null;
  // Its first input comes free, so that the line of the new place can go through it.
  const alone = setOperand({ parts: [part], wires: [] }, part.id, firstIn(part), "").parts[0]!;
  const moved = insert(remove(graph, ids), spot, alone);
  return moved && sorted(moved);
}

/** An assignment at an output; at an input that has only an operand, for example of a coil, beside it. */
export function addCoil(graph: MirrorGraph, near: number, part: MirrorPart): MirrorGraph {
  const from = partOf(graph, near);
  if (!from) return addPart(graph, part);
  if (!isCoil(from)) return connect(addPart(graph, part), near, powerOut(from), part.id, "in");
  const wire = graph.wires.find(([, , to, into]) => to === near && into === "in");
  const next = addPart(graph, part);
  if (wire) return connect(next, wire[0], wire[1], part.id, "in");
  return from.reads?.in ? setOperand(next, part.id, "in", from.reads.in) : next;
}

/** One more input that a line ends in, or a gate where an operand stands. */
export function addInput(graph: MirrorGraph, id: number): { graph: MirrorGraph; pin: string } | null {
  const part = partOf(graph, id);
  const next = resize(graph, id, 1);
  return part && next !== graph ? { graph: next, pin: `${pinsOf(part).ins.some((n) => /^in\d+$/.test(n)) ? "in" : "out"}${partOf(next, id)!.card}` } : null;
}

export const fresh = (graph: MirrorGraph, name: string, title?: string): MirrorPart => newPart(graph, INSTRUCTIONS().find((i) => i.name === name && (!title || i.title === title))!);
