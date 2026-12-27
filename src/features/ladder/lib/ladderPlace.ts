/**
 * Placing, moving and removing any number of ladder elements at once: the one
 * implementation behind drag & drop, paste and Delete.
 *
 * Constraints:
 * - Order inside a network is kept. A coil in the middle of a series does not
 *   mean the same as a coil at its end, so nothing is re-sorted on the way.
 * - Branches hold plain elements only. A parallel group never enters a branch.
 * - No operation leaves an empty branch: the compiler refuses one.
 */
import type { LadderElement, ParallelNode, Rung, RungNode } from "../../../shared/lib/types";
import { newId } from "../elements/_shared/id";
import { findInRung } from "./ladderMove";
import { isCoilNode, makeParallelGroup } from "./ladderEdit";

/** Where elements can be put. `index` counts what is drawn, from the left. */
export type DropSlot =
  /** Before the leading OR block, which then becomes an ordinary group. */
  | { rungId: string; kind: "start" }
  | { rungId: string; kind: "series"; index: number }
  | { rungId: string; kind: "or"; branch: number; index: number }
  | { rungId: string; kind: "par"; groupId: string; branch: number; index: number }
  /** A new branch in parallel with this element or group. */
  | { rungId: string; kind: "beside"; targetId: string }
  | { rungId: string; kind: "coil"; index: number };

/** Slot keys around one drawn element, for the zones that take a drop. */
export interface CellSlots {
  before: string;
  after: string;
  /** In parallel with the element. */
  beside?: string;
  /** Above and below instead of left and right: the output rail. */
  stacked?: boolean;
}

export interface Fragment {
  logic: RungNode[];
  coils: LadderElement[];
}

export const slotKey = (slot: DropSlot): string => JSON.stringify(slot);

const isGroup = (n: RungNode): n is ParallelNode => n.type === "parallel";

export function rungElements(rung: Rung): LadderElement[] {
  return [
    ...(rung.or_branches ?? []).flat(),
    ...rung.elements.flatMap((n) => (isGroup(n) ? n.branches.flat() : [n])),
  ];
}

/** Ids of the plain elements that `ids` stand for: a group stands for its content. */
export function expandIds(rungs: Rung[], ids: Iterable<string>): Set<string> {
  const wanted = new Set(ids);
  const out = new Set<string>();
  for (const rung of rungs) {
    for (const el of (rung.or_branches ?? []).flat()) if (wanted.has(el.id)) out.add(el.id);
    for (const n of rung.elements) {
      if (!isGroup(n)) {
        if (wanted.has(n.id)) out.add(n.id);
        continue;
      }
      for (const el of n.branches.flat()) {
        if (wanted.has(n.id) || wanted.has(el.id)) out.add(el.id);
      }
    }
  }
  return out;
}

/**
 * The chosen elements in drawing order. A group stays a group when all of it is
 * chosen; a part of it is a plain series.
 */
export function pick(rungs: Rung[], ids: Iterable<string>): Fragment {
  const chosen = expandIds(rungs, ids);
  const logic: RungNode[] = [];
  const coils: LadderElement[] = [];
  const has = (el: LadderElement) => chosen.has(el.id);
  const add = (branches: LadderElement[][], id: string) => {
    if (branches.length > 1 && branches.every((b) => b.length > 0 && b.every(has))) {
      logic.push(makeParallelGroup(id, branches));
    } else {
      logic.push(...branches.flat().filter(has));
    }
  };
  for (const rung of rungs) {
    if (rung.or_branches?.length) add(rung.or_branches, newId("par"));
    for (const n of rung.elements) {
      if (isGroup(n)) add(n.branches, n.id);
      else if (has(n)) (isCoilNode(n) ? coils : logic).push(n as LadderElement);
    }
  }
  return { logic, coils };
}

/** Remove elements; a group left with one branch becomes a plain series. */
export function removeFromRung(rung: Rung, ids: ReadonlySet<string>): Rung {
  const keep = (branches: LadderElement[][]) =>
    branches.map((b) => b.filter((e) => !ids.has(e.id))).filter((b) => b.length > 0);
  const touched = (branches: LadderElement[][]) => branches.some((b) => b.some((e) => ids.has(e.id)));

  const elements: RungNode[] = [];
  for (const n of rung.elements) {
    if (!isGroup(n)) {
      if (!ids.has(n.id)) elements.push(n);
      continue;
    }
    if (!touched(n.branches)) {
      elements.push(n);
      continue;
    }
    const branches = keep(n.branches);
    if (branches.length === 1) elements.push(...branches[0]!);
    else if (branches.length > 1) elements.push({ ...n, branches });
  }

  let or_branches = rung.or_branches ?? [];
  if (touched(or_branches)) {
    or_branches = keep(or_branches);
    if (or_branches.length === 1) {
      elements.unshift(...or_branches[0]!);
      or_branches = [];
    }
  }
  return { ...rung, elements, or_branches };
}

/** Index in `elements` of the n-th drawn logic node (or coil). */
function indexInElements(elements: RungNode[], n: number, coils: boolean): number {
  const at: number[] = [];
  elements.forEach((node, i) => {
    if (isCoilNode(node) === coils) at.push(i);
  });
  if (n < at.length) return at[n]!;
  if (at.length > 0) return at[at.length - 1]! + 1;
  return coils ? elements.length : 0;
}

function insertAt<T>(list: T[], index: number, items: T[]): T[] {
  return [...list.slice(0, index), ...items, ...list.slice(index)];
}

function insertBranch(branches: LadderElement[][], after: number, items: LadderElement[]) {
  return insertAt(branches, after + 1, [items]);
}

/** Put logic nodes at a slot. Null when the slot cannot take them. */
export function placeLogic(rung: Rung, logic: RungNode[], slot: DropSlot): Rung | null {
  if (logic.length === 0 || logic.some(isCoilNode)) return null;
  const or = rung.or_branches ?? [];

  if (slot.kind === "series") {
    const at = indexInElements(rung.elements, slot.index, false);
    return { ...rung, or_branches: or, elements: insertAt(rung.elements, at, logic) };
  }
  if (slot.kind === "start") {
    const block: RungNode[] =
      or.length > 1 ? [makeParallelGroup(newId("par"), or)] : or.flat();
    return { ...rung, or_branches: [], elements: [...logic, ...block, ...rung.elements] };
  }
  if (slot.kind === "coil" || logic.some(isGroup)) return null;
  const items = logic as LadderElement[];

  if (slot.kind === "or") {
    if (!or[slot.branch]) return null;
    return {
      ...rung,
      or_branches: or.map((b, i) => (i === slot.branch ? insertAt(b, slot.index, items) : b)),
    };
  }
  if (slot.kind === "par") {
    let found = false;
    const elements = rung.elements.map((n) => {
      if (!isGroup(n) || n.id !== slot.groupId || !n.branches[slot.branch]) return n;
      found = true;
      return {
        ...n,
        branches: n.branches.map((b, i) => (i === slot.branch ? insertAt(b, slot.index, items) : b)),
      };
    });
    return found ? { ...rung, or_branches: or, elements } : null;
  }

  const loc = findInRung(rung.elements, or, slot.targetId);
  if (!loc) return null;
  if (loc.kind === "or") return { ...rung, or_branches: insertBranch(or, loc.branch, items) };
  const at = loc.kind === "par" ? loc.groupIndex : loc.index;
  const target = rung.elements[at]!;
  if (isCoilNode(target)) return null;
  const next = isGroup(target)
    ? {
        ...target,
        branches: insertBranch(
          target.branches,
          loc.kind === "par" ? loc.branch : target.branches.length - 1,
          items,
        ),
      }
    : makeParallelGroup(newId("par"), [[target], items]);
  return {
    ...rung,
    or_branches: or,
    elements: rung.elements.map((n, i) => (i === at ? next : n)),
  };
}

/** Put coils on the output rail; past the last one without an index. */
export function placeCoils(rung: Rung, coils: LadderElement[], index = Infinity): Rung {
  const at = indexInElements(rung.elements, index, true);
  return { ...rung, elements: insertAt(rung.elements, at, coils) };
}

/** Put a fragment into the network of `slot`. Null when any of it does not fit. */
export function placeFragment(rungs: Rung[], part: Fragment, slot: DropSlot): Rung[] | null {
  const rung = rungs.find((r) => r.id === slot.rungId);
  if (!rung || part.logic.length + part.coils.length === 0) return null;
  let next: Rung | null = rung;
  if (part.logic.length > 0) {
    const at: DropSlot =
      slot.kind === "coil" ? { rungId: rung.id, kind: "series", index: Infinity } : slot;
    next = placeLogic(rung, part.logic, at);
    if (!next) return null;
  }
  if (part.coils.length > 0) {
    next = placeCoils(next, part.coils, slot.kind === "coil" ? slot.index : Infinity);
  }
  const done = next;
  return rungs.map((r) => (r.id === rung.id ? done : r));
}

const MOVING = "moving:";

function mapIds<T extends RungNode>(node: T, change: (id: string) => string): T {
  if (node.type === "parallel") {
    const branches = node.branches.map((b) => b.map((e) => mapIds(e, change)));
    return { ...node, id: change(node.id), branches };
  }
  return { ...node, id: change(node.id) };
}

export function mapFragmentIds(part: Fragment, change: (id: string) => string): Fragment {
  return {
    logic: part.logic.map((n) => mapIds(n, change)),
    coils: part.coils.map((n) => mapIds(n, change)),
  };
}

/**
 * Move elements to a slot of any network. Null when nothing would change or the
 * slot cannot take them.
 *
 * The elements are first inserted under temporary ids and the originals removed
 * after that, so the slot means the drawing that the user pointed at.
 */
export function moveToSlot(rungs: Rung[], ids: Iterable<string>, slot: DropSlot): Rung[] | null {
  const chosen = expandIds(rungs, ids);
  const target = rungs.find((r) => r.id === slot.rungId);
  if (!target || chosen.size === 0) return null;
  if (slot.kind === "beside" && expandIds([target], [slot.targetId]).size > 0) {
    const beside = expandIds([target], [slot.targetId]);
    if ([...beside].every((id) => chosen.has(id))) return null;
  }

  // What the slot does not take stays, as long as it already is in this network.
  const here = new Set(rungElements(target).map((e) => e.id));
  const moving = pick(rungs, chosen);
  const allHere = [...chosen].every((id) => here.has(id));
  if (allHere) {
    if (slot.kind === "coil") moving.logic = [];
    else moving.coils = [];
  }
  const movingIds = expandIds(
    [{ id: "", comment: "", enabled: true, or_branches: [], elements: [...moving.logic, ...moving.coils] }],
    [...moving.logic, ...moving.coils].map((n) => n.id),
  );

  const placed = placeFragment(rungs, mapFragmentIds(moving, (id) => MOVING + id), slot);
  if (!placed) return null;
  const restore = (id: string) => (id.startsWith(MOVING) ? id.slice(MOVING.length) : id);
  const next = placed.map((r) => {
    if (r.id !== target.id && !rungElements(r).some((e) => movingIds.has(e.id))) return r;
    const left = removeFromRung(r, movingIds);
    return {
      ...left,
      elements: left.elements.map((n) => mapIds(n, restore)),
      or_branches: left.or_branches.map((b) => b.map((e) => mapIds(e, restore))),
    };
  });
  return JSON.stringify(next) === JSON.stringify(rungs) ? null : next;
}

/** The slot right after an element: where paste and a new instruction go. */
export function slotAfter(rung: Rung, id: string): DropSlot | null {
  const loc = findInRung(rung.elements, rung.or_branches ?? [], id);
  if (!loc) return null;
  const rungId = rung.id;
  if (loc.kind === "or") return { rungId, kind: "or", branch: loc.branch, index: loc.index + 1 };
  if (loc.kind === "par") {
    return { rungId, kind: "par", groupId: loc.groupId, branch: loc.branch, index: loc.index + 1 };
  }
  const node = rung.elements[loc.index]!;
  const same = rung.elements.slice(0, loc.index).filter((n) => isCoilNode(n) === isCoilNode(node));
  return { rungId, kind: isCoilNode(node) ? "coil" : "series", index: same.length + 1 };
}

/**
 * Open a new branch around the chosen elements: around one element, or around
 * neighbours in the main series. Null when they do not stand side by side.
 */
export function openBranch(rung: Rung, ids: Iterable<string>, items: LadderElement[]): Rung | null {
  const chosen = expandIds([rung], ids);
  if (chosen.size === 0) return null;
  const covers = (n: RungNode) =>
    isGroup(n) ? n.branches.flat().every((e) => chosen.has(e.id)) : chosen.has(n.id);
  const at = rung.elements.flatMap((n, i) => (covers(n) ? [i] : []));
  const nodes = at.map((i) => rung.elements[i]!);
  if (nodes.length > 1 && expandIds([rung], nodes.map((n) => n.id)).size === chosen.size) {
    const inRow = at.every((i, k) => k === 0 || i === at[k - 1]! + 1);
    if (!inRow || nodes.some((n) => isGroup(n) || isCoilNode(n))) return null;
    const group = makeParallelGroup(newId("par"), [nodes as LadderElement[], items]);
    const elements = [...rung.elements];
    elements.splice(at[0]!, nodes.length, group);
    return { ...rung, elements };
  }
  // Several elements of one branch: the new branch goes beside the whole branch.
  const locs = [...chosen].map((id) => findInRung(rung.elements, rung.or_branches ?? [], id)!);
  const branch = (l: (typeof locs)[number]) =>
    l.kind === "series" ? l.index : l.kind === "or" ? `or${l.branch}` : `${l.groupId}:${l.branch}`;
  const whole = nodes.length === 1 && isGroup(nodes[0]!) ? nodes[0].id : null;
  if (!whole && new Set(locs.map(branch)).size !== 1) return null;
  const targetId = whole ?? [...chosen][0]!;
  return placeLogic(rung, items, { rungId: rung.id, kind: "beside", targetId });
}
