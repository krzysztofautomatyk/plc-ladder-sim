/**
 * Where the contacts, branches and coils of a ladder stand: rungs hang on the rail, a parallel
 * branch leaves the line below and comes back up, and the coils of all rungs are in one column.
 */
import type { MirrorGraph } from "../../../shared/types/mirror";
import { isCoil } from "../model/instructions";
import type { Spot } from "./ladEdit";
import { isTest } from "./ladEdit";
import { membersOf, parse, type Elem, type Item, type Par, type Seq } from "./ladTree";
import { beside, LINE, LIVE_ROW, measure, ROW, textWidth, type Layout, type Show, type Wire } from "./shapes";

/** A place on the drawing where something can be put. */
export interface Place {
  spot: Spot;
  x: number;
  y: number;
}
export interface Ladder extends Layout {
  places: Place[];
  /** Ends of open branches. */
  loose: { id: number; x: number; y: number }[];
}

const RAIL = 8;
/** Wire in front of and behind an element. */
const SIDE = 13;
const PAD = 12;
const BRANCH = 12;
const RUNG = 20;

type From = [part: number, pin: string];
interface Size {
  width: number;
  /** Above and below the line. */
  up: number;
  down: number;
  draw: (x: number, y: number, from: From, right?: number) => From;
}

export function layoutLadder(graph: MirrorGraph, show: Show = (text) => text, live = false): Ladder | null {
  const rungs = parse(graph);
  if (!rungs) return null;
  const row = live ? LIVE_ROW : ROW;
  const plan: Ladder = { boxes: [], wires: [], width: 0, height: 0, places: [], loose: [] };
  const wire = (from: From, points: Wire["points"], more: Partial<Wire> = {}) => {
    const [first, ...rest] = points;
    if (rest.some(([x, y]) => x !== first![0] || y !== first![1])) plan.wires.push({ points, from: from[0], out: from[1], ...more });
  };
  const place = (spot: Spot, x: number, y: number) => plan.places.push({ spot, x, y });

  function elem(e: Elem, clear: number): Size {
    const box = measure(e.part, { ins: new Set([e.into, ...Object.keys(e.side)]), outs: new Set() }, true, show, row);
    const into = box.left.find((p) => p.name === e.into) ?? box.left[0];
    const base = into?.y ?? 12;
    // An input with contacts of its own needs room for them, below what stands to the left.
    const sides = Object.entries(e.side).map(([pin, items]) => ({ pin, items, size: list(items, 0) }));
    let free = clear;
    let moved = 0;
    for (const pin of box.left) {
      pin.y += moved;
      const side = sides.find((s) => s.pin === pin.name);
      if (!side) continue;
      const wanted = base + free + (side.items.length ? side.size.up : 0) + 8;
      if (pin.y < wanted) {
        moved += wanted - pin.y;
        pin.y = wanted;
      }
      free = pin.y - base + side.size.down;
    }
    box.height += moved;
    const over = Math.max(0, ...[...box.above, ...(box.below ? [box.below] : [])].map((l) => (textWidth(l.shown) - box.width) / 2 + (live ? 34 : 4)));
    const before = Math.max(SIDE, over, beside(box.left) + 6);
    const after = Math.max(SIDE, over, beside(box.right) + 6);
    const under = box.below ? LINE + 14 : live && box.shape !== "box" ? 4 : 0;
    return {
      width: before + box.width + after,
      up: base + (box.above.length ? box.above.length * LINE + 6 : 4),
      down: Math.max(box.height - base + under, free),
      draw(x, y, from) {
        box.x = x + before;
        box.y = y - base;
        plan.boxes.push(box);
        wire(from, [[x, y], [box.x, y]], { to: e.id, into: e.into });
        place({ at: "before", id: e.id }, x + 5, y);
        if (box.shape !== "coil") place({ at: "under", id: e.id }, box.x + box.width / 2, box.y + box.height + (box.below ? LINE + 6 : 4));
        for (const { pin, items, size } of sides) {
          const at = y - base + box.left.find((p) => p.name === pin)!.y;
          const left = Math.max(RAIL, items.length ? RAIL : box.x - 30);
          const end = items.length ? size.draw(RAIL, at, [0, ""]) : ([0, ""] as From);
          wire(end, [[left + (items.length ? size.width : 0), at], [box.x, at]], { to: e.id, into: pin });
        }
        for (const pin of box.left) if (pin.name !== e.into && pin.hole && /^(R|LD|CD|R1|S1)$/i.test(pin.name)) place({ at: "side", id: e.id, pin: pin.name }, box.x - 8, y - base + pin.y);
        const out: From = [e.id, e.out];
        if (box.right.length) wire(out, [[box.x + box.width, y], [x + this.width, y]]);
        return out;
      },
    };
  }

  function par(p: Par, clear: number): Size {
    const all = p.branches.map((b) => list(b, clear));
    const width = Math.max(24, ...all.map((s) => s.width)) + 2 * PAD;
    const ys = [0];
    for (let i = 1; i < all.length; i++) ys.push(ys[i - 1]! + all[i - 1]!.down + BRANCH + Math.max(12, all[i]!.up));
    return {
      width,
      up: all[0]!.up,
      down: ys.at(-1)! + all.at(-1)!.down,
      draw(x, y, from) {
        const [a, b] = [x + PAD, x + width - PAD];
        wire(from, [[x, y], [a, y]]);
        place({ at: "before", id: p.id }, x + 5, y);
        const out: From = [p.id, "out"];
        const ends: From[] = [];
        for (const [i, size] of all.entries()) {
          const at = y + ys[i]!;
          const branch = p.branches[i]!.flatMap(membersOf);
          if (i) wire(from, [[a, y + ys[i - 1]!], [a, at]], { branch });
          const end = size.draw(a, at, from);
          wire(end, [[a + size.width, at], [b, at]], { branch });
          ends.push(end);
        }
        // On its way up the line takes the current of every branch below.
        for (let i = 1; i < all.length; i++) wire(ends[i]!, [[b, y + ys[i]!], [b, y + ys[i - 1]!]], { branch: p.branches[i]!.flatMap(membersOf), also: ends.slice(i + 1) });
        wire(out, [[b, y], [x + width, y]]);
        return out;
      },
    };
  }

  /** Items in series. With `right`, the coils at the end stand at the right side of the drawing. */
  function list(items: Item[], clear: number): Size {
    const all: Size[] = [];
    let [width, up, down] = [0, 12, 8];
    for (const item of items) {
      const size: Size = item.kind === "par" ? par(item, Math.max(clear, down)) : elem(item, Math.max(clear, down));
      all.push(size);
      width += size.width;
      up = Math.max(up, size.up);
      down = Math.max(down, size.down);
    }
    let coils = items.length;
    while (coils > 0 && items[coils - 1]!.kind === "elem" && isCoil((items[coils - 1] as Elem).part)) coils -= 1;
    return {
      width,
      up,
      down,
      draw(x, y, from, right) {
        let [at, now] = [x, from];
        for (const [i, size] of all.entries()) {
          if (i === coils && right !== undefined) {
            const shifted = right - all.slice(i).reduce((sum, s) => sum + s.width, 0);
            wire(now, [[at, y], [shifted, y]]);
            at = shifted;
          }
          now = size.draw(at, y, now);
          at += size.width;
        }
        const last = items.at(-1);
        if (last && !(last.kind === "elem" && ["Jump", "JumpNot", "Return", "TrCoil", "SvCoil", "IlCoil"].includes(last.part.name))) place({ at: "after", id: last.id }, at - 5, y);
        return now;
      },
    };
  }

  function seq(s: Seq): Size {
    const own = list(s.items, 0);
    if (!s.tails.length) {
      const last = s.items.at(-1);
      const open = last && (last.kind === "par" || isTest(last.part));
      return {
        ...own,
        draw(x, y, from, right) {
          const end = own.draw(x, y, from, right);
          if (open) plan.loose.push({ id: membersOf(last).at(-1)!, x: x + own.width, y });
          return end;
        },
      };
    }
    const tails = s.tails.map(seq);
    const ys = [0];
    for (let i = 1; i < tails.length; i++) ys.push(ys[i - 1]! + (i === 1 ? Math.max(tails[0]!.down, own.down) : tails[i - 1]!.down) + BRANCH + tails[i]!.up);
    return {
      width: own.width + PAD + Math.max(...tails.map((t) => t.width)),
      up: Math.max(own.up, tails[0]!.up),
      down: Math.max(own.down, ys.at(-1)! + tails.at(-1)!.down),
      draw(x, y, from, right) {
        const end = own.draw(x, y, from);
        const at = x + own.width;
        for (const [i, tail] of tails.entries()) {
          const branch = s.tails[i]!.items.flatMap(membersOf);
          if (i) wire(end, [[at, y + ys[i - 1]!], [at, y + ys[i]!]], { branch });
          wire(end, [[at, y + ys[i]!], [at + PAD, y + ys[i]!]], { branch });
          tail.draw(at + PAD, y + ys[i]!, end, right);
        }
        return end;
      },
    };
  }

  const all = rungs.map(seq);
  const right = RAIL + 6 + Math.max(150, ...all.map((s) => s.width));
  let y = 0;
  for (const [i, size] of all.entries()) {
    y += size.up;
    wire([0, ""], [[RAIL, y], [RAIL + 6, y]]);
    size.draw(RAIL + 6, y, [0, ""], right);
    y += size.down + RUNG;
    place({ at: "rung", id: rungs[i]!.items[0]!.id }, RAIL, y - RUNG / 2);
  }
  if (!all.length) {
    // An empty network is a rail with a rung that waits.
    wire([0, ""], [[RAIL, 24], [right, 24]]);
    place({ at: "rung", id: 0 }, RAIL + 40, 24);
    y = 48;
  }
  wire([0, ""], [[RAIL, 0], [RAIL, y]]);
  return { ...plan, width: Math.ceil(right) + 14, height: y };
}
