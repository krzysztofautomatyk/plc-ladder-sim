/** Calls of a block whose interface has changed: their pins as the block has them now. */
import type { MirrorBody, MirrorGraph, MirrorItem, MirrorPart } from "../../../shared/types/mirror";
import { callPart, operandOf } from "./edit";
import { pinsOf } from "./instructions";

export interface Renewed {
  body: MirrorBody;
  /** Calls that were changed. */
  count: number;
  /** Operands and wires that had a pin which is gone: `iOld := "Start"`. */
  lost: string[];
}

const pinText = (part: MirrorPart) => JSON.stringify([part.call ?? "", (part.pins ?? []).map(([name, section, type]) => [name, section, type.toLowerCase()])]);
const only = <T>(all: Record<string, T> | undefined, keep: (pin: string) => boolean) => all && Object.fromEntries(Object.entries(all).filter(([pin]) => keep(pin)));

/** What a pin was used for; the pin has gone or stands at the other side now. */
function renewGraph(graph: MirrorGraph, item: MirrorItem, lost: string[]): { graph: MirrorGraph; count: number } {
  let { wires } = graph;
  let count = 0;
  const parts = graph.parts.map((part) => {
    if (!part.call || part.name.toLowerCase() !== item.name.toLowerCase()) return part;
    const fresh = callPart({ parts: [], wires: [] }, item);
    if (pinText(fresh) === pinText(part)) return part;
    count += 1;
    const [was, now] = [pinsOf(part), pinsOf(fresh)];
    const stays = (pin: string) => (was.outs.includes(pin) ? now.outs.includes(pin) : now.ins.includes(pin));
    for (const pin of new Set([...Object.keys(part.reads ?? {}), ...Object.keys(part.writes ?? {})])) if (!stays(pin)) lost.push(`${pin} := ${operandOf(part, pin)}`);
    wires = wires.filter(([from, out, to, into]) => {
      const pin = from === part.id && !stays(out) ? out : to === part.id && !stays(into) ? into : "";
      if (pin) lost.push(pin);
      return !pin;
    });
    return {
      ...part,
      call: fresh.call,
      pins: fresh.pins,
      reads: only(part.reads, stays),
      writes: only(part.writes, stays),
      open: part.open?.filter(stays),
      negated: part.negated?.filter(stays),
      instance: fresh.call === "FB" ? part.instance : undefined,
    };
  });
  return { graph: count ? { ...graph, parts, wires } : graph, count };
}

/** Null when every call in the drawings fits. Calls in STL and SCL are text and stay as they are. */
export function renewCalls(body: MirrorBody, item: MirrorItem): Renewed | null {
  const lost: string[] = [];
  let count = 0;
  const renew = <T extends MirrorGraph | null | undefined>(graph: T): T => {
    if (!graph) return graph;
    const done = renewGraph(graph, item, lost);
    count += done.count;
    return done.graph as T;
  };
  const nets = (all: MirrorBody["networks"]) => all.map((n) => (n.graph ? { ...n, graph: renew(n.graph) } : n));
  const s = body.sequence;
  const next: MirrorBody = { ...body, networks: nets(body.networks) };
  if (s) {
    next.sequence = {
      ...s,
      ...(s.before && { before: nets(s.before) }),
      ...(s.after && { after: nets(s.after) }),
      steps: s.steps.map((step) => ({ ...step, conditions: step.conditions.map(([kind, graph]): [string, MirrorGraph] => [kind, renew(graph)]) })),
      transitions: s.transitions.map((one) => ({ ...one, graph: renew(one.graph) })),
    };
  }
  return count ? { body: next, count, lost } : null;
}

/** The parameters that a call sees, to tell whether calls can still fit. */
export const faceOf = (body: MirrorBody): string =>
  JSON.stringify(body.sections.filter((s) => ["Input", "Output", "InOut", "Return"].includes(s.name)).map((s) => [s.name, s.members.map((m) => [m.name, m.type])]));
