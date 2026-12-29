/** Places in a drawn network that can be clicked, written to or dropped on. */
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import type { Load } from "../desk/drag.svelte";
import { callPart, isOutput, newPart } from "../model/edit";
import { pinType } from "../model/instructions";
import { goes, typeOf, type Scope } from "../model/operands";
import { fits, insert as intoFbd } from "./fbdEdit";
import type { Layout } from "./graphLayout";
import { insert as intoLad, joints, move as moveLad, type Spot } from "./ladEdit";
import type { Ladder, Place } from "./ladLayout";
import { textWidth } from "./shapes";
import { mirror } from "../../mirror/mirror.svelte";

export interface Field {
  part: number;
  pin: string;
  text: string;
  hole: string;
  x: number;
  y: number;
  width: number;
}

/** The operands with their places on the drawing. */
export function fieldsOf(plan: Layout): Field[] {
  return plan.boxes.flatMap((b) => {
    const mid = b.x + b.width / 2;
    const at = (pin: string, text: string, shown: string, hole: string, x: number, y: number): Field => ({ part: b.id, pin, text, hole, x, y, width: Math.max(28, textWidth(shown)) });
    return [
      ...b.above.map((l, i) => {
        const f = at(l.pin, l.text, l.shown, l.hole, 0, b.y - 18 - (b.above.length - 1 - i) * 15);
        return { ...f, x: mid - f.width / 2 };
      }),
      ...(b.below ? [b.below].map((l) => {
        const f = at(l.pin, l.text, l.shown, l.hole, 0, b.y + b.height + 3);
        return { ...f, x: mid - f.width / 2 };
      }) : []),
      ...b.left.filter((p) => p.shown).map((p) => {
        const f = at(p.name, p.text, p.shown, p.hole, 0, b.y + p.y - 8);
        return { ...f, x: b.x - 18 - f.width };
      }),
      ...b.right.filter((p) => p.shown).map((p) => at(p.name, p.text, p.shown, p.hole, b.x + b.width + 18, b.y + p.y - 8)),
    ];
  });
}

export const isLadder = (plan: Layout): plan is Ladder => "places" in plan;

/** Inputs and outputs of the boxes of FBD that a line can go to or come from. */
export function pinSpots(graph: MirrorGraph, plan: Layout): (Place & { out: boolean })[] {
  if (isLadder(plan)) return [];
  return plan.boxes.flatMap((b) => [
    ...b.left.map((p) => ({ spot: { at: "input", id: b.id, pin: p.name } as Spot, x: b.x - 7, y: b.y + p.y, out: false })),
    ...b.right.filter((p) => b.part && isOutput(b.part, p.name)).map((p) => ({ spot: { at: "output", id: b.id, pin: p.name } as Spot, x: b.x + b.width + 7, y: b.y + p.y, out: true })),
  ]).filter((p) => graph.parts.some((x) => x.id === p.spot.id));
}

/** A drop: where it is and which spot it means. */
export type Aim = Place & { field?: Field; to?: number };

/** Where a thing that is dragged may go in this network. */
export function aims(graph: MirrorGraph, ladder: boolean, plan: Layout, load: Load, sheet: string, scope: Scope): Aim[] {
  if (load.kind === "network") return [];
  if (load.kind === "operand") {
    const type = typeOf(load.text, scope);
    return fieldsOf(plan).filter((f) => {
      const part = graph.parts.find((p) => p.id === f.part);
      return !!part && f.pin !== "instance" && f.pin !== "label" && (!type || goes(type, pinType(part, f.pin)));
    }).map((f) => ({ spot: { at: "after", id: f.part }, x: f.x + f.width / 2, y: f.y + 8, field: f }));
  }
  if (load.kind === "wire") {
    if (load.sheet !== sheet) return [];
    if (isLadder(plan)) {
      const can = joints(graph, load.from);
      return plan.places.filter((p) => p.spot.at === "before" || p.spot.at === "after").flatMap((p): Aim[] => {
        const id = can.includes(p.spot.id) && p.spot.at === "after" ? p.spot.id : 0;
        return id ? [{ ...p, to: id }] : [];
      }).concat(can.flatMap((id): Aim[] => {
        const end = plan.wires.find((w) => w.from === id && w.points.length === 2 && w.points[0]![1] === w.points[1]![1]);
        return end ? [{ spot: { at: "after", id }, x: end.points[1]![0] - 3, y: end.points[0]![1], to: id }] : [];
      }));
    }
    return pinSpots(graph, plan).filter((p) => p.spot.at === "input" && fits(graph, load.from, load.pin, p.spot.id, (p.spot as { pin: string }).pin));
  }
  // What it would become is tried out: only places that take it are shown.
  const parts: MirrorPart[] = [];
  if (load.kind === "instruction") parts.push(newPart(graph, load.what));
  else if (load.kind === "block") {
    const item = mirror.items.get(load.id);
    if (!item || !["FB", "FC"].includes(item.class ?? "")) return [];
    parts.push(callPart(graph, item));
  }
  if (isLadder(plan)) {
    const ids = load.kind === "parts" ? load.ids : null;
    const own = load.kind === "parts" && load.sheet === sheet;
    return plan.places.filter(({ spot }) => {
      if (!ids) return intoLad(graph, spot, parts) !== null;
      if (own) return moveLad(graph, ids, spot) !== null;
      return true;
    });
  }
  const free: Aim = { spot: { at: "free", id: 0 }, x: 40, y: plan.height + 10 };
  if (load.kind === "parts") return [...pinSpots(graph, plan).filter((p) => !load.ids.has(p.spot.id)), ...(load.sheet === sheet ? [] : [free])];
  return [...pinSpots(graph, plan).filter((p) => intoFbd(graph, p.spot, parts[0]!) !== null), ...(ladder ? [] : [free])];
}

/** The one next to the pointer. */
export function nearest(all: Aim[], x: number, y: number): Aim | null {
  let best: Aim | null = null;
  let least = Infinity;
  for (const aim of all) {
    // Lines are far apart up and down and long from left to right.
    const far = Math.hypot(aim.x - x, (aim.y - y) * 2);
    if (far < least) [best, least] = [aim, far];
  }
  return best;
}
