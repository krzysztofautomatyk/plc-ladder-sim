/** The chart in points: how big each step is, where the lines go and where something can be put in. */
import type { MirrorSequence } from "../../../shared/types/mirror";
import { conditionText } from "./actions";
import { isStep, numberOf } from "./chain";
import { layoutChart, type Edge, type Node } from "./chart";

export const BOX = 150;
const [GAP, LINE, STEP, WAY] = [34, 18, 34, 30];
/** Width of a letter of the table beside a step. */
const LETTER = 6.7;
const MOST = 26;

export interface Place extends Node {
  /** The middle of the line and the top of the element. */
  x: number;
  y: number;
  /** Top of its row, and how high the row is. */
  height: number;
  init: boolean;
  name: string;
  rows: [string, string][];
  condition: string;
}
export interface Drawn {
  places: Place[];
  lines: { d: string; from: string; to: string }[];
  /** Double lines of branches that run at the same time. */
  doubles: { x1: number; x2: number; y: number }[];
  jumps: { from: string; to: string; x: number; y: number; text: string }[];
  /** Transitions with nothing behind them. */
  ends: { key: string; x: number; y: number }[];
  /** Names of the transitions that jump to a step. */
  into: Map<string, string[]>;
  width: number;
  height: number;
}

const cut = (text: string, most = MOST) => (text.length > most ? `${text.slice(0, most - 1)}…` : text);

export function draw(q: MirrorSequence): Drawn {
  const plan = layoutChart(q);
  const steps = new Map(q.steps.map((s) => [s.number, s]));
  const ways = new Map(q.transitions.map((x) => [x.number, x]));
  const rowsOf = (n: Node): [string, string][] => (isStep(n.key) ? steps.get(numberOf(n.key))!.actions.map(([h, a]): [string, string] => [h.replace(/\s+/g, " "), cut(a.replace(/\s+/g, " "))]) : []);
  const textOf = (n: Node) => (isStep(n.key) ? "" : cut(conditionText(ways.get(numberOf(n.key))!.graph), MOST + 6));

  const wide = Array<number>(plan.cols).fill(BOX / 2);
  const high = Array<number>(plan.rows).fill(0);
  const parts = plan.nodes.map((n) => ({ n, rows: rowsOf(n), condition: textOf(n) }));
  for (const { n, rows, condition } of parts) {
    const beside = isStep(n.key) ? (rows.length ? BOX / 2 + 8 + Math.max(...rows.map(([h, a]) => 58 + a.length * LETTER + (h.length > 5 ? 20 : 0))) : BOX / 2) : Math.max(70, condition.length * LETTER) + 60;
    wide[n.col] = Math.max(wide[n.col]!, beside);
    high[n.row] = Math.max(high[n.row]!, isStep(n.key) ? Math.max(STEP, rows.length * 19 + 2) : WAY);
  }
  const left: number[] = [];
  let x = 20;
  for (const w of wide) {
    left.push(x + BOX / 2);
    x += BOX / 2 + w + GAP;
  }
  const tops: number[] = [];
  // Above the first step there is room for the names of the ways that come back to it.
  let y = 26;
  for (const h of high) {
    tops.push(y);
    y += h + 2 * LINE;
  }

  const places = parts.map(({ n, rows, condition }): Place => {
    const s = isStep(n.key) ? steps.get(numberOf(n.key))! : ways.get(numberOf(n.key))!;
    return { ...n, x: left[n.col]!, y: tops[n.row]!, height: high[n.row]!, init: "init" in s && s.init, name: s.name, rows, condition };
  });
  const at = new Map(places.map((p) => [p.key, p]));
  const under = (p: Place) => p.y + (isStep(p.key) ? STEP : WAY / 2);
  const foot = (p: Place) => p.y + p.height + LINE;
  const middle = (p: Place) => p.y + (isStep(p.key) ? 0 : WAY / 2);
  const group = (edges: Edge[], side: "from" | "to") => {
    const all = new Map<string, Edge[]>();
    for (const e of edges) all.set(e[side], [...(all.get(e[side]) ?? []), e]);
    return all;
  };
  const doubles: Drawn["doubles"] = [];
  const lines = plan.edges.map((e) => {
    const [a, b] = [at.get(e.from)!, at.get(e.to)!];
    // The line crosses just above what it goes to when several come together, else just below where it starts.
    const cross = a.x === b.x ? under(a) : a.x < b.x && plan.edges.filter((o) => o.to === e.to).length < 2 ? foot(a) - 6 : b.y - LINE + 6;
    return { from: e.from, to: e.to, d: `M${a.x} ${under(a)}V${cross}H${b.x}V${middle(b)}` };
  });
  const stretch = (key: string, others: string[], y: number) => {
    const xs = [key, ...others].map((k) => at.get(k)!.x);
    if (Math.max(...xs) > Math.min(...xs)) doubles.push({ x1: Math.min(...xs) - 12, x2: Math.max(...xs) + 12, y });
  };
  for (const [key, all] of group(plan.edges, "from")) if (!isStep(key) && all.length > 1) stretch(key, all.map((e) => e.to), foot(at.get(key)!) - 6);
  for (const [key, all] of group(plan.edges, "to")) if (!isStep(key) && all.length > 1) stretch(key, all.map((e) => e.from), at.get(key)!.y - LINE + 6);

  const jumps = plan.jumps.map((e, i) => {
    const a = at.get(e.from)!;
    const nth = plan.jumps.slice(0, i).filter((j) => j.from === e.from).length;
    return { ...e, x: a.x + nth * 40, y: under(a), text: `${e.to} ${at.get(e.to)?.name ?? ""}` };
  });
  const into = new Map([...group(plan.jumps, "to")].map(([k, all]) => [k, all.map((e) => e.from)]));
  const leads = new Set([...plan.edges, ...plan.jumps].map((e) => e.from));
  const ends = places.filter((p) => !isStep(p.key) && !leads.has(p.key)).map((p) => ({ key: p.key, x: p.x, y: under(p) }));
  return { places, lines, doubles, jumps, ends, into, width: x, height: y + 16 };
}
