/**
 * A LAD network as one sees it: rungs from the power rail, contacts in series, branches in parallel.
 * The file of TIA Portal has only parts and wires. Every edit goes through this tree and back, so an
 * edit can not leave a loose wire, a parallel branch of one or two currents into one pin.
 */
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { powerIn, powerOut } from "../model/instructions";

export interface Elem {
  kind: "elem";
  id: number;
  part: MirrorPart;
  into: string;
  out: string;
  /** Contacts that lead from the rail to another input, such as R of a counter. */
  side: Record<string, Item[]>;
}
export interface Par {
  kind: "par";
  id: number;
  part: MirrorPart;
  branches: Item[][];
}
export type Item = Elem | Par;
/** Items in series; at their end the current may go on in several ways. */
export interface Seq {
  items: Item[];
  tails: Seq[];
}

type Wire = MirrorGraph["wires"][number];

/** The coil at the end of a transition, an interlock or a supervision of GRAPH. */
export const isCondition = (part: MirrorPart) => ["TrCoil", "SvCoil", "IlCoil"].includes(part.name);

const key = (w: Wire) => `${w[0]}|${w[1].toLowerCase()}|${w[2]}|${w[3].toLowerCase()}`;

export const elemOf = (part: MirrorPart): Elem => ({ kind: "elem", id: part.id, part, into: powerIn(part), out: powerOut(part), side: {} });

/** Adds a way from the rail to an end; what it shares with the ones before is there once. */
export function grow(seqs: Seq[], way: Item[]) {
  const seq = seqs.find((s) => s.items[0]!.id === way[0]!.id);
  if (!seq) return void seqs.push({ items: way, tails: [] });
  let same = 0;
  while (same < seq.items.length && same < way.length && seq.items[same]!.id === way[same]!.id) same += 1;
  const rest = way.slice(same);
  if (!rest.length) return;
  if (same < seq.items.length) {
    seq.tails = [{ items: seq.items.slice(same), tails: seq.tails }];
    seq.items = seq.items.slice(0, same);
  }
  grow(seq.tails, rest);
}

/** The tree of a network, or null for one that is not made of series and parallel. */
export function parse(graph: MirrorGraph): Seq[] | null {
  const parts = new Map(graph.parts.map((p) => [p.id, p]));
  const into = new Map<number, Wire[]>();
  const from = new Set<number>();
  for (const w of graph.wires) {
    if ((w[0] !== 0 && !parts.has(w[0])) || !parts.has(w[2])) return null;
    into.set(w[2], [...(into.get(w[2]) ?? []), w]);
    from.add(w[0]);
  }
  const known = new Map<number, Item[]>();
  const open = new Set<number>();
  const fail = new Error("not a ladder");

  /** Everything from the rail up to and with this part. */
  function chain(id: number): Item[] {
    const done = known.get(id);
    if (done) return done;
    if (open.has(id)) throw fail;
    open.add(id);
    const part = parts.get(id)!;
    const wires = into.get(id) ?? [];
    let all: Item[];
    // A gate of FBD has no place on a rung.
    if (!part.call && ["A", "X"].includes(part.name)) throw fail;
    if (part.name === "O" && !part.call) {
      if (part.reads || part.negated?.length || wires.length < 1) throw fail;
      const ways = [...wires].sort((a, b) => Number(a[3].slice(2)) - Number(b[3].slice(2))).map((w) => source(w));
      let same = 0;
      while (ways.every((way) => way[same] && way[same]!.id === ways[0]![same]!.id)) same += 1;
      all = [...ways[0]!.slice(0, same), { kind: "par", id, part, branches: ways.map((way) => way.slice(same)) }];
    } else {
      const wired = wires.map((w) => w[3]);
      const power = powerIn(part, wired);
      if (part.reads?.[power] !== undefined) throw fail;
      const elem: Elem = { kind: "elem", id, part, into: power, out: powerOut(part), side: {} };
      let before: Item[] = [];
      for (const w of wires) {
        if (w[3] === power) before = source(w);
        else elem.side[w[3]] = source(w);
      }
      all = [...before, elem];
    }
    open.delete(id);
    known.set(id, all);
    return all;
  }
  function source(w: Wire): Item[] {
    if (w[0] === 0) return [];
    const way = chain(w[0]);
    const last = way.at(-1)!;
    if (last.kind === "elem") {
      if (known.has(-w[0]) && last.out !== w[1]) throw fail;
      known.set(-w[0], []);
      last.out = w[1];
    }
    return way;
  }

  const rungs: Seq[] = [];
  try {
    for (const p of graph.parts) if (!from.has(p.id)) grow(rungs, chain(p.id));
  } catch (e) {
    if (e === fail) return null;
    throw e;
  }
  // What can not be written back as it was is not a ladder.
  const back = emit(rungs, graph);
  const loose = graph.parts.filter((p) => !(into.get(p.id) ?? []).some((w) => w[3] === powerIn(p, [w[3]]))).length;
  const was = new Set(graph.wires.map(key));
  const now = new Set(back.wires.map(key));
  const added = [...now].filter((k) => !was.has(k));
  if (back.parts.length !== graph.parts.length || [...was].some((k) => !now.has(k))) return null;
  if (added.length > loose || added.some((k) => !k.startsWith("0|"))) return null;
  return rungs;
}

/** Back to parts and wires, in the order in which they are worked: rung by rung, branches from the top. */
export function emit(rungs: Seq[], graph: MirrorGraph = { parts: [], wires: [] }): MirrorGraph {
  const parts: MirrorPart[] = [];
  const wires: Wire[] = [];
  type End = [number, string];
  const list = (items: Item[], start: End): End => {
    let at = start;
    for (const item of items) at = one(item, at);
    return at;
  };
  const one = (item: Item, at: End): End => {
    if (item.kind === "par") {
      const ends = item.branches.map((b) => list(b, at));
      parts.push({ ...item.part, card: ends.length });
      ends.forEach((end, i) => wires.push([end[0], end[1], item.id, `in${i + 1}`]));
      return [item.id, "out"];
    }
    for (const [pin, items] of Object.entries(item.side)) {
      const end = list(items, [0, ""]);
      wires.push([end[0], end[1], item.id, pin]);
    }
    const wired = [item.into, ...Object.keys(item.side)];
    // A condition without a contact says nothing; the rail would make a supervision respond for ever.
    const silent = isCondition(item.part) && at[0] === 0;
    const left = item.part.open?.filter((o) => (silent && o === item.into) || !wired.includes(o));
    parts.push(left ? { ...item.part, open: left } : item.part);
    if (!silent) wires.push([at[0], at[1], item.id, item.into]);
    return [item.id, item.out];
  };
  const seq = (s: Seq, at: End) => {
    const end = list(s.items, at);
    for (const tail of s.tails) seq(tail, end);
  };
  for (const rung of rungs) seq(rung, [0, ""]);
  return { ...graph, parts, wires };
}

// ---------------------------------------------------------------------------
// Looking around
// ---------------------------------------------------------------------------

/** Every element, in the order of reading. */
export function elems(rungs: Seq[]): Elem[] {
  const out: Elem[] = [];
  const items = (all: Item[]) => {
    for (const i of all) {
      if (i.kind === "par") i.branches.forEach(items);
      else {
        out.push(i);
        Object.values(i.side).forEach(items);
      }
    }
  };
  const seq = (s: Seq) => {
    items(s.items);
    s.tails.forEach(seq);
  };
  rungs.forEach(seq);
  return out;
}
export const idsIn = (item: Item): number[] =>
  item.kind === "par" ? [item.id, ...item.branches.flat().flatMap(idsIn)] : [item.id, ...Object.values(item.side).flat().flatMap(idsIn)];
/** Elements only: a branch is chosen when all of its elements are. */
export const membersOf = (item: Item): number[] => (item.kind === "par" ? item.branches.flat().flatMap(membersOf) : [item.id]);

export interface Home {
  list: Item[];
  at: number;
  /** Set for a list that is a rung or the way on after a split. */
  seq: Seq | null;
  siblings: Seq[] | null;
  /** The parallel branches that the list is one of. */
  par: Par | null;
  /** Another input of a box that the list leads to. */
  side: Elem | null;
  /** Nothing but the rail is in front of the outermost branches. */
  atRail: boolean;
}

export function homeOf(rungs: Seq[], id: number): Home | null {
  type Where = Pick<Home, "seq" | "siblings" | "par" | "side"> & { rail: boolean };
  const items = (list: Item[], where: Where): Home | null => {
    for (const [at, i] of list.entries()) {
      const atRail = where.rail && at === 0;
      if (i.id === id) return { list, at, seq: where.seq, siblings: where.siblings, par: where.par, side: where.side, atRail };
      const inner =
        i.kind === "par"
          ? i.branches.map((b) => items(b, { seq: null, siblings: null, par: i, side: null, rail: atRail }))
          : Object.values(i.side).map((b) => items(b, { seq: null, siblings: null, par: null, side: i, rail: true }));
      const found = inner.find(Boolean);
      if (found) return found;
    }
    return null;
  };
  const seqs = (all: Seq[], rail: boolean): Home | null => {
    for (const s of all) {
      const found = items(s.items, { seq: s, siblings: all, par: null, side: null, rail }) ?? seqs(s.tails, false);
      if (found) return found;
    }
    return null;
  };
  return seqs(rungs, true);
}
