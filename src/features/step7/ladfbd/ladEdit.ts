/** Changes of a LAD network the way TIA Portal makes them: put in, branch, join, move, take away. */
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { goesOn, isCoil, isContact, COMPARES, known } from "../model/instructions";
import { elemOf, elems, emit, homeOf, idsIn, isCondition, parse, type Elem, type Home, type Item, type Par, type Seq } from "./ladTree";

/** A place in a network. It names its neighbour, so it stays right while the network changes. */
export type Spot =
  /** In series, in front of or behind an element or parallel branches. */
  | { at: "before" | "after"; id: number }
  /** In parallel with an element. */
  | { at: "under"; id: number }
  /** A new branch that begins behind an element; 0 is the rail. */
  | { at: "branch"; id: number }
  /** A new rung under the one with this element; 0 is the first. */
  | { at: "rung"; id: number }
  /** In front of an input that is not the current of the rung. */
  | { at: "side"; id: number; pin: string }
  /** FBD: in front of an input, behind an output, or a new path of logic. */
  | { at: "input" | "output"; id: number; pin: string }
  | { at: "free"; id: 0 };

export const spotKey = (s: Spot) => `${s.at}|${s.id}|${"pin" in s ? s.pin : ""}`;

export const nextId = (graph: MirrorGraph) => Math.max(20, ...graph.parts.map((p) => p.id)) + 1;

const copy = (rungs: Seq[]): Seq[] => structuredClone(rungs);
/** A contact, a comparison or branches of them: what may stand in a parallel branch behind other logic. */
export const isTest = (part: MirrorPart) => isContact(part) || COMPARES.includes(part.name) || ["OK", "NotOk"].includes(part.name);
const onlyTests = (items: Item[]): boolean => items.every((i) => (i.kind === "par" ? i.branches.every(onlyTests) : isTest(i.part) && i.part.name !== "Not"));
const hasCoil = (items: Item[]): boolean => items.some((i) => (i.kind === "par" ? i.branches.some(hasCoil) : isCoil(i.part)));
/** What ends a rung: a coil or a box. */
const isEnd = (i: Item | undefined) => i?.kind === "elem" && !isTest(i.part);

/** Where a list of items goes in `spot`, or nothing when it is not allowed there. */
function put(rungs: Seq[], spot: Spot, items: Item[], ids: () => number): boolean {
  if (!items.length || spot.at === "input" || spot.at === "output" || spot.at === "free") return false;
  if (spot.at === "rung") {
    const at = spot.id ? rungs.findIndex((r) => seqIds(r).includes(spot.id)) + 1 : 0;
    rungs.splice(at, 0, { items, tails: [] });
    return true;
  }
  if (spot.at === "side") {
    const box = elems(rungs).find((e) => e.id === spot.id);
    if (!box || !onlyTests(items)) return false;
    box.side[spot.pin] = [...(box.side[spot.pin] ?? []), ...items];
    if (box.part.reads) delete box.part.reads[spot.pin];
    return true;
  }
  if (spot.at === "branch" && !spot.id) {
    rungs.push({ items, tails: [] });
    return true;
  }
  const home = homeOf(rungs, spot.id);
  if (!home) return false;
  if (spot.at === "branch") return branch(home, items);
  if (spot.at === "under") return under(rungs, home, home.at, home.at, items, ids);
  if ((home.par || home.side) && hasCoil(items)) return false;
  if (home.side && !onlyTests(items)) return false;
  if (home.par && !homeAtRail(rungs, home.par.id) && !onlyTests(items)) return false;
  const at = home.at + (spot.at === "after" ? 1 : 0);
  const before = home.list[at - 1];
  // Nothing goes on behind a jump or a condition.
  if (before?.kind === "elem" && !goesOn(before.part)) return false;
  const last = items.at(-1)!;
  if (last.kind === "elem" && !goesOn(last.part) && (at < home.list.length || home.seq?.tails.length)) return false;
  home.list.splice(at, 0, ...items);
  return true;
}

const homeAtRail = (rungs: Seq[], id: number) => homeOf(rungs, id)?.atRail ?? false;
const seqIds = (s: Seq): number[] => [...s.items.flatMap(idsIn), ...s.tails.flatMap(seqIds)];

/** A way of its own that begins behind an element. */
function branch(home: Home, items: Item[]): boolean {
  const { seq } = home;
  if (!seq) return false;
  const rest = seq.items.slice(home.at + 1);
  if (rest.length) seq.tails = [{ items: rest, tails: seq.tails }];
  seq.items = seq.items.slice(0, home.at + 1);
  if (!seq.tails.length) seq.items.push(...items);
  else seq.tails.push({ items, tails: [] });
  return true;
}

function under(rungs: Seq[], home: Home, from: number, to: number, items: Item[], ids: () => number): boolean {
  const range = home.list.slice(from, to + 1);
  if (!range.length || hasCoil(range) || hasCoil(items)) return false;
  const rail = home.atRail || (from === 0 && !home.par && !home.side && !!home.seq && rungs.includes(home.seq));
  if (!rail && !(onlyTests(range) && onlyTests(items))) return false;
  // In parallel with a whole branch is one more branch, not branches within a branch.
  if (home.par && range.length === home.list.length) {
    const at = home.par.branches.indexOf(home.list);
    home.par.branches.splice(at + 1, 0, items);
    return true;
  }
  const only = range[0]!;
  if (range.length === 1 && only.kind === "par") {
    only.branches.push(items);
    return true;
  }
  const id = ids();
  const par: Par = { kind: "par", id, part: { id, name: "O", card: 2 }, branches: [range, items] };
  home.list.splice(from, range.length, par);
  return true;
}

/** Takes elements away and closes the gaps: a branch without elements goes, a lone branch joins the line. */
export function prune(rungs: Seq[], gone: ReadonlySet<number>): Seq[] {
  const items = (all: Item[]): Item[] =>
    all.flatMap((i): Item[] => {
      if (i.kind === "elem") {
        if (gone.has(i.id)) return [];
        const side: Elem["side"] = {};
        const open: string[] = [];
        for (const [pin, list] of Object.entries(i.side)) {
          const left = items(list);
          if (left.length || !list.length) side[pin] = left;
          else open.push(pin);
        }
        const part = open.length ? { ...i.part, open: [...(i.part.open ?? []), ...open] } : i.part;
        return [{ ...i, part, side }];
      }
      let branches = i.branches.map((b) => ({ was: b.length, now: items(b) })).filter(({ was, now }) => now.length || !was).map(({ now }) => now);
      branches = branches.flatMap((b) => (b.length === 1 && b[0]!.kind === "par" ? b[0]!.branches : [b]));
      if (branches.length < 2) return branches[0] ?? [];
      if (branches.every((b) => !b.length)) return [];
      return [{ ...i, branches }];
    });
  const seq = (s: Seq): Seq[] => {
    const own = items(s.items);
    const tails = s.tails.flatMap(seq);
    if (!own.length) return tails;
    if (tails.length === 1) return [{ items: [...own, ...tails[0]!.items], tails: tails[0]!.tails }];
    return [{ items: own, tails }];
  };
  return rungs.flatMap(seq);
}

const work = (graph: MirrorGraph, change: (rungs: Seq[], ids: () => number) => Seq[] | null): MirrorGraph | null => {
  const was = parse(graph);
  if (!was) return null;
  let next = nextId(graph);
  const rungs = change(copy(was), () => next++);
  return rungs && emit(prune(rungs, new Set()), graph);
};

/** Puts new parts in; null when they may not stand there. */
export const insert = (graph: MirrorGraph, spot: Spot, parts: MirrorPart[]): MirrorGraph | null =>
  work(graph, (rungs, ids) => {
    const free = () => Math.max(ids(), ...parts.map((p) => p.id + 1));
    return put(rungs, spot, parts.map((p) => elemOf(structuredClone(p))), free) ? rungs : null;
  });

export const remove = (graph: MirrorGraph, gone: Iterable<number>): MirrorGraph | null => {
  const rungs = parse(graph);
  return rungs && emit(prune(copy(rungs), new Set(gone)), graph);
};

/** The chosen elements with the branches between them, as rungs of their own. */
export function pick(graph: MirrorGraph, wanted: ReadonlySet<number>): MirrorGraph | null {
  const rungs = parse(graph);
  if (!rungs) return null;
  const all = elems(rungs).map((e) => e.id);
  const left = prune(copy(rungs), new Set(all.filter((id) => !wanted.has(id))));
  return emit(left);
}

/** Other numbers for all parts, from `first` on. */
export function renumber(graph: MirrorGraph, first: number): MirrorGraph {
  const to = new Map(graph.parts.map((p, i) => [p.id, first + i]));
  return {
    ...graph,
    parts: graph.parts.map((p) => ({ ...structuredClone(p), id: to.get(p.id)! })),
    wires: graph.wires.map(([a, out, b, into]) => [to.get(a) ?? 0, out, to.get(b)!, into]),
  };
}

/** Puts in what was copied. One rung goes in series, several become rungs of their own. */
export const paste = (graph: MirrorGraph, spot: Spot, clip: MirrorGraph): { graph: MirrorGraph; ids: number[] } | null => {
  const fresh = renumber(clip, nextId(graph));
  const added = parse(fresh);
  if (!added?.length) return null;
  let next = nextId(fresh);
  const done = work(graph, (rungs) => {
    if (added.length === 1 && !added[0]!.tails.length) return put(rungs, spot, added[0]!.items, () => next++) ? rungs : null;
    const home = spot.id ? rungs.findIndex((r) => seqIds(r).includes(spot.id)) : spot.at === "rung" ? -1 : rungs.length - 1;
    rungs.splice(home + 1, 0, ...added);
    return rungs;
  });
  return done && { graph: done, ids: fresh.parts.map((p) => p.id) };
};

/** Moves elements to another place; they keep their numbers and operands. */
export function move(graph: MirrorGraph, ids: ReadonlySet<number>, spot: Spot): MirrorGraph | null {
  if (ids.has(spot.id)) return null;
  const chosen = pick(graph, ids);
  const items = chosen && parse(chosen);
  if (!items || items.length !== 1) return null;
  const minus = (all: Item[]): Item[] =>
    all.map((i) => (i.kind === "par"
      ? { ...i, id: -i.id, part: { ...i.part, id: -i.id }, branches: i.branches.map(minus) }
      : { ...i, id: -i.id, part: { ...i.part, id: -i.id }, side: Object.fromEntries(Object.entries(i.side).map(([k, v]) => [k, minus(v)])) }));
  const seq = (s: Seq): Seq => ({ items: minus(s.items), tails: s.tails.map(seq) });
  const only = seq(items[0]!);
  const moved = work(graph, (rungs, next) => {
    if (only.tails.length) {
      if (spot.at !== "rung") return null;
      rungs.splice(spot.id ? rungs.findIndex((r) => seqIds(r).includes(spot.id)) + 1 : 0, 0, only);
    } else if (!put(rungs, spot, only.items, next)) return null;
    return prune(rungs, ids);
  });
  if (!moved) return null;
  // The branches that went along may be there twice for a moment: the old ones are gone by now, or they keep their number.
  const used = new Set(moved.parts.filter((p) => p.id > 0).map((p) => p.id));
  let next = Math.max(nextId(graph), nextId(moved));
  const to = new Map<number, number>();
  for (const p of moved.parts) if (p.id < 0) to.set(p.id, used.has(-p.id) ? next++ : -p.id);
  const back = (id: number) => to.get(id) ?? id;
  return { ...moved, parts: moved.parts.map((p) => ({ ...p, id: back(p.id) })), wires: moved.wires.map(([a, o, b, i]) => [back(a), o, back(b), i]) };
}

/** A contact in parallel with the chosen ones, from the first to the last. */
export const parallel = (graph: MirrorGraph, ids: ReadonlySet<number>, parts: MirrorPart[]): MirrorGraph | null =>
  work(graph, (rungs, next) => {
    const range = rangeOf(rungs, ids);
    if (!range) return null;
    const free = () => Math.max(next(), ...parts.map((p) => p.id + 1));
    return under(rungs, range.home, range.from, range.to, parts.map((p) => elemOf(structuredClone(p))), free) ? rungs : null;
  });

/** The items of one line that cover the chosen elements. */
function rangeOf(rungs: Seq[], ids: ReadonlySet<number>): { home: Home; from: number; to: number } | null {
  const first = [...ids][0];
  let home = first === undefined ? null : homeOf(rungs, first);
  while (home) {
    const inside = home.list.flatMap((item, at) => (idsIn(item).some((id) => ids.has(id)) ? [at] : []));
    const all = new Set(home.list.flatMap(idsIn));
    if ([...ids].every((id) => all.has(id))) return { home, from: Math.min(...inside), to: Math.max(...inside) };
    home = home.par ? homeOf(rungs, home.par.id) : home.side ? homeOf(rungs, home.side.id) : null;
  }
  return null;
}

/** A coil goes to the end of the rung; when there is one, it gets a branch of its own. */
export function addCoil(graph: MirrorGraph, near: number, part: MirrorPart): MirrorGraph | null {
  return work(graph, (rungs) => {
    const elem = elemOf(structuredClone(part));
    if (!rungs.length || !near) return (rungs.push({ items: [elem], tails: [] }), rungs);
    let home = homeOf(rungs, near);
    while (home && !home.seq) home = homeOf(rungs, home.par?.id ?? home.side?.id ?? 0);
    if (!home?.seq) return null;
    const { seq } = home;
    const end = seq.items.at(-1);
    if (!seq.tails.length && !(end?.kind === "elem" && isCoil(end.part))) return (seq.items.push(elem), rungs);
    // Beside a coil: both take the current from the same point.
    let at = home.at;
    const own = seq.items[at];
    if (own?.kind === "elem" && isCoil(own.part)) {
      while (at >= 0 && seq.items[at]!.kind === "elem" && isCoil((seq.items[at] as Elem).part)) at -= 1;
      if (at < 0) {
        const siblings = home.siblings!;
        siblings.splice(siblings.indexOf(seq) + 1, 0, { items: [elem], tails: [] });
        return rungs;
      }
    }
    return branch({ ...home, at }, [elem]) ? rungs : null;
  });
}

/** What the end of an open branch can be joined with: elements of the line above it. */
export function joints(graph: MirrorGraph, id: number): number[] {
  const rungs = parse(graph);
  return rungs ? (above(rungs, id)?.can ?? []) : [];
}
function above(rungs: Seq[], id: number) {
  const home = homeOf(rungs, id);
  if (!home?.seq || !home.siblings || home.seq.tails.length || isEnd(home.seq.items.at(-1))) return null;
  const at = home.siblings.indexOf(home.seq);
  const line = home.siblings[at - 1];
  if (!line) return null;
  const rail = home.siblings === rungs;
  const can: number[] = [];
  for (const item of line.items) {
    if (hasCoil([item]) || (!rail && !onlyTests([item]))) break;
    can.push(item.id);
  }
  return { home, line, can, rail, siblings: home.siblings };
}

/** Joins an open branch with the line above it, behind the element `to` or as far to the right as contacts go. */
export const join = (graph: MirrorGraph, id: number, to?: number): MirrorGraph | null =>
  work(graph, (rungs, ids) => {
    const found = above(rungs, id);
    if (!found) return null;
    const { home, line, can, rail, siblings } = found;
    const tests = can.filter((c) => onlyTests([line.items.find((i) => i.id === c)!]));
    const last = to ?? tests.at(-1) ?? can[0];
    if (last === undefined || !can.includes(last)) return null;
    const items = home.seq!.items;
    if (hasCoil(items) || (!rail && !onlyTests(items))) return null;
    const end = line.items.findIndex((i) => i.id === last);
    const range = line.items.slice(0, end + 1);
    const only = range[0]!;
    if (range.length === 1 && only.kind === "par") only.branches.push(items);
    else {
      const no = ids();
      line.items.splice(0, range.length, { kind: "par", id: no, part: { id: no, name: "O", card: 2 }, branches: [range, items] });
    }
    siblings.splice(siblings.indexOf(home.seq!), 1);
    return rungs;
  });

/** Where the next element goes when this one is chosen. */
export const behind = (id: number): Spot => ({ at: "after", id });

/** The order of the elements for the keyboard, and which ones are above and below. */
export const order = (graph: MirrorGraph): number[] => {
  const rungs = parse(graph);
  return rungs ? elems(rungs).map((e) => e.id) : graph.parts.map((p) => p.id);
};

/** Rungs that end without a coil or a box: TIA Portal does not take them. */
export function unfinished(graph: MirrorGraph): number[] {
  const rungs = parse(graph);
  if (!rungs) return [];
  const out: number[] = [];
  const look = (s: Seq) => {
    const last = s.items.at(-1);
    if (s.tails.length) s.tails.forEach(look);
    else if (last && !isEnd(last)) out.push(last.kind === "elem" ? last.id : (idsIn(last).at(-1) ?? last.id));
    else if (last?.kind === "elem" && last.part.name === "Not") out.push(last.id);
  };
  rungs.forEach(look);
  return out;
}

/** The fixed end of a condition of GRAPH stays. */
export const fixed = (part: MirrorPart) => isCondition(part);
export const nameOf = (part: MirrorPart) => (part.call ? part.name : (known(part)?.title ?? part.name));
