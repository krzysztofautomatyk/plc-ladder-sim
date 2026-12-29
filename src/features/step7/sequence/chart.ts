/**
 * Where the steps and transitions of a sequence stand: one below the other, branches side by side. Every
 * part of a branch has columns of its own, so nothing can lie on something else, whatever the links say.
 */
import type { MirrorSequence } from "../../../shared/types/mirror";
import { backOf, isStep, waysOf } from "./chain";

export interface Node {
  key: string;
  col: number;
  row: number;
  /** Nothing leads here from an initial step. */
  lost: boolean;
}
export interface Edge {
  from: string;
  to: string;
}
export interface Chart {
  nodes: Node[];
  /** Lines that go down. */
  edges: Edge[];
  /** Ways back up or across, drawn as arrows with a name. */
  jumps: Edge[];
  cols: number;
  rows: number;
}

export function layoutChart(q: MirrorSequence): Chart {
  const next = waysOf(q);
  const back = backOf(next);
  const inits = new Set(q.steps.filter((s) => s.init).map((s) => `S${s.number}`));
  const byNumber = (a: string, b: string) => Number(a.slice(1)) - Number(b.slice(1));
  const keys = [...next.keys()];
  const roots = [
    ...[...inits].sort(byNumber),
    ...keys.filter((k) => isStep(k) && !back.get(k)!.length).sort(byNumber),
    ...keys.filter((k) => !isStep(k) && !back.get(k)!.length).sort(byNumber),
    ...keys.filter(isStep).sort(byNumber),
    ...keys.filter((k) => !isStep(k)).sort(byNumber),
  ];
  const state = new Map<string, "open" | "done">();
  const group = new Map<string, number>();
  const children = new Map<string, string[]>();
  const [edges, jumps, order, tops]: [Edge[], Edge[], string[], string[]] = [[], [], [], []];
  const lost = new Set<string>();

  for (const root of roots) {
    if (state.has(root)) continue;
    const g = tops.push(root);
    const enter = (key: string) => {
      state.set(key, "open");
      group.set(key, g);
      children.set(key, []);
      order.push(key);
      if (!inits.has(root)) lost.add(key);
    };
    enter(root);
    // By hand and not by calls of itself: a sequence can have hundreds of steps.
    const stack = [{ key: root, at: 0 }];
    for (let top = stack.at(-1); top; top = stack.at(-1)) {
      const to = next.get(top.key)![top.at++];
      if (to === undefined) {
        state.set(top.key, "done");
        stack.pop();
      } else if (!state.has(to) && !inits.has(to)) {
        children.get(top.key)!.push(to);
        edges.push({ from: top.key, to });
        enter(to);
        stack.push({ key: to, at: 0 });
      } else if (state.get(to) === "done" && group.get(to) === g && !inits.has(to)) edges.push({ from: top.key, to });
      else jumps.push({ from: top.key, to });
    }
  }

  // Rows: below all that leads there.
  const waits = new Map(keys.map((k) => [k, 0]));
  for (const e of edges) waits.set(e.to, waits.get(e.to)! + 1);
  const row = new Map(keys.map((k) => [k, isStep(k) ? 0 : 1]));
  const down = new Map<string, string[]>();
  for (const e of edges) down.set(e.from, [...(down.get(e.from) ?? []), e.to]);
  const ready = keys.filter((k) => !waits.get(k));
  for (let key = ready.pop(); key; key = ready.pop()) {
    for (const to of down.get(key) ?? []) {
      row.set(to, Math.max(row.get(to)!, row.get(key)! + 1));
      waits.set(to, waits.get(to)! - 1);
      if (!waits.get(to)) ready.push(to);
    }
  }

  const width = new Map<string, number>();
  for (const key of [...order].reverse()) width.set(key, Math.max(1, children.get(key)!.reduce((sum, c) => sum + width.get(c)!, 0)));
  const col = new Map<string, number>();
  let left = 0;
  for (const top of tops) {
    col.set(top, left);
    left += width.get(top)!;
  }
  for (const key of order) {
    let at = col.get(key)!;
    for (const c of children.get(key)!) {
      col.set(c, at);
      at += width.get(c)!;
    }
  }
  return {
    nodes: order.map((key) => ({ key, col: col.get(key)!, row: row.get(key)!, lost: lost.has(key) })),
    edges,
    jumps,
    cols: left,
    rows: Math.max(0, ...row.values()) + 1,
  };
}
