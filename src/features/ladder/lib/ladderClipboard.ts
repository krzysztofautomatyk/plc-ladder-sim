/**
 * What Cut and Copy take and what Paste makes of it. A pasted element gets a new
 * id, because the engine keys its state by id, and a timer or counter a number
 * that no program of the project has: they share one engine.
 */
import type { LadderElement, LadderProgram, PlcProgramUnit, Rung, RungNode } from "../../../shared/lib/types";
import { newId } from "../elements/_shared/id";
import { pick, rungElements, type Fragment } from "./ladderPlace";

/** Labels of single elements live in the program metadata under this prefix. */
export const LABEL_KEY = "lbl:";

export type LadderClip =
  | { kind: "elements"; part: Fragment; labels: Record<string, string> }
  | { kind: "networks"; rungs: Rung[]; labels: Record<string, string> };

export interface Pasted<T> {
  content: T;
  /** Labels under the new element ids. */
  labels: Record<string, string>;
  /** Numbers that had to change, e.g. "T0 → T3". */
  renumbered: string[];
}

const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T;

function labelsOf(program: LadderProgram, elements: LadderElement[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const el of elements) {
    const label = program.metadata?.[LABEL_KEY + el.id];
    if (label) out[el.id] = label;
  }
  return out;
}

const flat = (nodes: RungNode[]): LadderElement[] =>
  nodes.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n]));

export function clipElements(program: LadderProgram, ids: Iterable<string>): LadderClip | null {
  const part = clone(pick(program.rungs, ids));
  const all = [...flat(part.logic), ...part.coils];
  if (all.length === 0) return null;
  return { kind: "elements", part, labels: labelsOf(program, all) };
}

export function clipNetworks(program: LadderProgram, rungIds: Iterable<string>): LadderClip | null {
  const wanted = new Set(rungIds);
  const rungs = clone(program.rungs.filter((r) => wanted.has(r.id)));
  if (rungs.length === 0) return null;
  return { kind: "networks", rungs, labels: labelsOf(program, rungs.flatMap(rungElements)) };
}

/** Numbers taken anywhere in the project. */
export function takenInstances(programs: PlcProgramUnit[]): { timers: Set<number>; counters: Set<number> } {
  const timers = new Set<number>();
  const counters = new Set<number>();
  for (const el of programs.flatMap((p) => p.program.rungs).flatMap(rungElements)) {
    if ("timer_index" in el) timers.add(el.timer_index);
    if ("counter_index" in el) counters.add(el.counter_index);
  }
  return { timers, counters };
}

function claim(taken: Set<number>, wanted: number): number {
  let n = wanted;
  if (taken.has(n)) {
    n = 0;
    while (taken.has(n)) n += 1;
  }
  taken.add(n);
  return n;
}

/** Makes fresh copies; one instance per paste, so copies never share a number. */
class Fresh {
  readonly labels: Record<string, string> = {};
  readonly renumbered: string[] = [];
  private readonly taken: ReturnType<typeof takenInstances>;
  constructor(
    programs: PlcProgramUnit[],
    private readonly source: Record<string, string>,
  ) {
    this.taken = takenInstances(programs);
  }

  element = (el: LadderElement): LadderElement => {
    const id = newId(el.id.split("_")[0] || "el");
    if (this.source[el.id]) this.labels[id] = this.source[el.id]!;
    if ("timer_index" in el) {
      const n = claim(this.taken.timers, el.timer_index);
      if (n !== el.timer_index) this.renumbered.push(`T${el.timer_index} → T${n}`);
      return { ...el, id, timer_index: n };
    }
    if ("counter_index" in el) {
      const n = claim(this.taken.counters, el.counter_index);
      if (n !== el.counter_index) this.renumbered.push(`C${el.counter_index} → C${n}`);
      return { ...el, id, counter_index: n };
    }
    return { ...el, id };
  };

  node = (n: RungNode): RungNode =>
    n.type === "parallel"
      ? { ...n, id: newId("par"), branches: n.branches.map((b) => b.map(this.element)) }
      : this.element(n);
}

export function freshFragment(
  part: Fragment,
  labels: Record<string, string>,
  programs: PlcProgramUnit[],
): Pasted<Fragment> {
  const fresh = new Fresh(programs, labels);
  const copy = clone(part);
  const content = { logic: copy.logic.map(fresh.node), coils: copy.coils.map(fresh.element) };
  return { content, labels: fresh.labels, renumbered: fresh.renumbered };
}

export function freshNetworks(
  rungs: Rung[],
  labels: Record<string, string>,
  programs: PlcProgramUnit[],
): Pasted<Rung[]> {
  const fresh = new Fresh(programs, labels);
  const content = clone(rungs).map((r) => ({
    ...r,
    id: newId("rung"),
    or_branches: (r.or_branches ?? []).map((b) => b.map(fresh.element)),
    elements: r.elements.map(fresh.node),
  }));
  return { content, labels: fresh.labels, renumbered: fresh.renumbered };
}
