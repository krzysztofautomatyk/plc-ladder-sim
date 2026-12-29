/**
 * Where the boxes and wires of an FBD network stand. TIA Portal keeps no places in its files, so
 * they are found again: power flows from left to right, a box stands next to what feeds it, and
 * its first input is level with the output that it takes. A LAD network that is no ladder is
 * drawn in the same way.
 */
import type { MirrorGraph } from "../../../shared/types/mirror";
import { layoutLadder } from "./ladLayout";
import { beside, HEAD, LINE, LIVE_ROW, measure, ROW, textWidth, type Ends, type Layout, type Placed, type Show, type Wire } from "./shapes";

export { textWidth, type Layout, type Placed, type Wire } from "./shapes";

const GAP = 34;

export function layoutGraph(graph: MirrorGraph, ladder = false, show: Show = (text) => text, live = false): Layout {
  const rungs = ladder ? layoutLadder(graph, show, live) : null;
  if (rungs) return rungs;
  const row = live ? LIVE_ROW : ROW;
  const ends = new Map<number, Ends>();
  const of = (id: number) => {
    if (!ends.has(id)) ends.set(id, { ins: new Set(), outs: new Set() });
    return ends.get(id)!;
  };
  for (const [from, out, to, into] of graph.wires) {
    of(from).outs.add(out);
    of(to).ins.add(into);
  }
  const boxes = new Map<number, Placed>();
  for (const part of graph.parts) boxes.set(part.id, measure(part, of(part.id), ladder, show, row));
  const wires = graph.wires.filter(([from, , to]) => (from === 0 || boxes.has(from)) && boxes.has(to));

  // Column: one more than the longest way from the left. A loop ends the search.
  const feeds = new Map<number, [number, string, string][]>();
  for (const [from, out, to, into] of wires) {
    if (from === 0) continue;
    feeds.set(to, [...(feeds.get(to) ?? []), [from, out, into]]);
  }
  const column = new Map<number, number>();
  const visiting = new Set<number>();
  const rank = (id: number): number => {
    const known = column.get(id);
    if (known !== undefined) return known;
    if (visiting.has(id)) return 0;
    visiting.add(id);
    const own = Math.max(-1, ...(feeds.get(id) ?? []).map(([from]) => rank(from))) + 1;
    visiting.delete(id);
    column.set(id, own);
    return own;
  };
  for (const id of boxes.keys()) rank(id);

  // Rows: from the ends of the network back to what feeds them.
  const free: number[] = [];
  const done = new Set<number>();
  const pinY = (box: Placed, side: "left" | "right", name: string) => box[side].find((p) => p.name === name)?.y ?? HEAD;
  const aboveOf = (box: Placed) => box.above.length * LINE + 4;
  const place = (id: number, wanted: number) => {
    if (done.has(id)) return;
    done.add(id);
    const box = boxes.get(id)!;
    const at = column.get(id)!;
    let top = Math.max(wanted, (free[at] ?? 0) + aboveOf(box));
    const sources = [...(feeds.get(id) ?? [])].sort((a, b) => pinY(box, "left", a[2]) - pinY(box, "left", b[2]));
    let first = true;
    for (const [from, out, into] of sources) {
      if (done.has(from)) continue;
      const source = boxes.get(from)!;
      place(from, top + pinY(box, "left", into) - pinY(source, "right", out));
      // The first input is level with its source, so the box moves down with it.
      if (first) top = Math.max(top, source.y + pinY(source, "right", out) - pinY(box, "left", into));
      first = false;
    }
    box.y = top;
    free[at] = Math.max(free[at] ?? 0, top + box.height + 10);
  };
  const used = new Set(wires.map(([from]) => from));
  let next = 0;
  const lowest = () => Math.max(0, ...[...done].map((id) => boxes.get(id)!.y + boxes.get(id)!.height));
  for (const box of boxes.values()) {
    if (used.has(box.id)) continue;
    // Several results of one signal stand below each other.
    const joined = (feeds.get(box.id) ?? []).some(([from]) => done.has(from));
    place(box.id, joined ? 0 : next);
    next = lowest() + 12;
  }
  for (const box of boxes.values()) place(box.id, next);

  // Columns get the width of their widest box and of the texts beside it.
  const count = Math.max(0, ...column.values()) + 1;
  const all = [...boxes.values()];
  let x = ladder ? 20 : 8;
  /** Where the vertical wires in front of a column stand: left of the texts there. */
  const lane0: number[] = [];
  for (let i = 0; i < count; i++) {
    const own = all.filter((b) => column.get(b.id) === i);
    const room = Math.max(0, ...own.map((b) => beside(b.left)));
    const over = Math.max(0, ...own.flatMap((b) => b.above.map((t) => (textWidth(t.shown) - b.width) / 2)));
    if (i) x += GAP;
    lane0[i] = x - 6;
    x += Math.max(room, over);
    const width = Math.max(0, ...own.map((b) => b.width));
    for (const b of own) b.x = x;
    const after = Math.max(0, ...own.map((b) => b.width - width + beside(b.right)));
    x += width + Math.max(after, over);
  }

  const lines: Wire[] = [];
  const rail: number[] = [];
  const lanes = new Map<string, number>();
  for (const [from, out, to, into] of wires) {
    const b = boxes.get(to)!;
    const end: [number, number] = [b.x, b.y + pinY(b, "left", into)];
    if (from === 0) {
      rail.push(end[1]);
      lines.push({ points: [[8, end[1]], end], from: 0, out: "", to, into });
      continue;
    }
    const a = boxes.get(from)!;
    const start: [number, number] = [a.x + a.width, a.y + pinY(a, "right", out)];
    // One lane for each output, so that two signals do not run into one.
    const gap = `${column.get(to)}`;
    const key = `${gap}:${from}:${out}`;
    if (!lanes.has(key)) lanes.set(key, [...lanes.keys()].filter((k) => k.startsWith(`${gap}:`)).length);
    const middle = Math.max(start[0] + 4, lane0[column.get(to)!]! - ((lanes.get(key)! * 6) % 24));
    lines.push({
      points: start[1] === end[1] ? [start, end] : [start, [middle, start[1]], [middle, end[1]], end],
      from,
      out,
      to,
      into,
    });
  }
  const height = Math.max(0, ...all.map((b) => b.y + b.height)) + 10;
  if (rail.length) lines.push({ points: [[8, 0], [8, height]], from: 0, out: "" });
  return { boxes: all, wires: lines, width: Math.ceil(x) + 12, height };
}
