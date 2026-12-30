/**
 * What differs between two states of one network, element by element. An element is found again by its id, then by its
 * content, then by one shared value, so a network that came anew from an import is still compared and not replaced.
 */
import { t } from "../../../shared/i18n/index.svelte";
import { fieldsOf, fieldText, timeText, TYPE_NAMES, typeFamily } from "../../../shared/ladder/elementFields";
import { isRightRailElement } from "../../../shared/ladder/ladderLayout";
import { NUM_NAMES } from "../../../shared/ladder/numberTypes";
import type { LadderElement, Rung } from "../../../shared/types";

export type MarkKind = "added" | "removed" | "changed" | "moved";
export interface Mark {
  kind: MarkKind;
  text: string;
}
export type Marks = ReadonlyMap<string, Mark>;

/** A network with the names that the program gives to its elements. */
export interface Side {
  rung: Rung;
  labels: Record<string, string>;
}

interface Placed {
  el: LadderElement;
  /** The wire it stands on: the main one, the coils or one branch. */
  wire: string;
}

function placed(rung: Rung): Placed[] {
  const all: Placed[] = [];
  const add = (els: LadderElement[], wire: string) => all.push(...els.map((el) => ({ el, wire })));
  rung.or_branches.forEach((branch, i) => add(branch, `or:${i}`));
  for (const node of rung.elements) {
    if (node.type === "parallel") node.branches.forEach((branch, i) => add(branch, `${node.id}:${i}`));
    else add([node], isRightRailElement(node) ? "coils" : "main");
  }
  return all;
}

const OPERATIONS: Record<string, string> = { eq: "=", ne: "≠", gt: ">", ge: "≥", lt: "<", le: "≤", add: "+", sub: "−", mul: "×", div: "÷", p: "P_TRIG", n: "N_TRIG" };

/** Everything that a person can set on an element, by its name on the screen. */
function values(el: LadderElement, label: string): Map<string, string> {
  const all = new Map([[t("Rodzaj"), TYPE_NAMES()[el.type]]]);
  const raw = el as unknown as Record<string, unknown>;
  for (const { key, label: name, kind } of fieldsOf(el)) {
    all.set(name, kind === "time" ? timeText(Number(raw[key])) : fieldText(el, key));
  }
  if (typeof raw.op === "string") all.set(t("Działanie"), OPERATIONS[raw.op] ?? raw.op.toUpperCase());
  if ("data_type" in el || el.type === "math" || el.type === "move" || el.type === "compare" || el.type === "function") {
    all.set(t("Typ liczby"), NUM_NAMES[(el as { data_type?: keyof typeof NUM_NAMES }).data_type ?? "word"]);
  }
  if (el.type === "convert") all.set(t("Typ liczby"), `${NUM_NAMES[el.from]} → ${NUM_NAMES[el.to]}`);
  if (label) all.set(t("Etykieta"), label);
  return all;
}

const EMPTY = "—";

function differences(before: Map<string, string>, after: Map<string, string>): string[] {
  const names = new Set([...before.keys(), ...after.keys()]);
  return [...names]
    .filter((name) => (before.get(name) ?? "") !== (after.get(name) ?? ""))
    .map((name) => `${name}: ${before.get(name) || EMPTY} → ${after.get(name) || EMPTY}`);
}

/** Positions of a longest run that keeps its order; everything else has moved. */
export function inOrder(places: number[]): Set<number> {
  const best: number[] = [];
  const from: number[] = [];
  places.forEach((place, i) => {
    let low = 0;
    let high = best.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (places[best[middle]!]! < place) low = middle + 1;
      else high = middle;
    }
    from[i] = low ? best[low - 1]! : -1;
    best[low] = i;
  });
  const kept = new Set<number>();
  for (let i = best.at(-1) ?? -1; i >= 0; i = from[i]!) kept.add(i);
  return kept;
}

/** Pairs the rest of both lists by the first rule that fits. */
export function pairUp<T>(before: T[], after: T[], rules: ((a: T, b: T) => boolean)[]): Map<T, T> {
  const pairs = new Map<T, T>();
  const free = new Set(before);
  for (const fits of rules) {
    for (const b of after) {
      if (pairs.has(b)) continue;
      for (const a of free) {
        if (!fits(a, b)) continue;
        pairs.set(b, a);
        free.delete(a);
        break;
      }
    }
  }
  return pairs;
}

/** Which wire of the new network continues which one of the old, judged by what stands on them. */
function wires(pairs: Map<Placed, Placed>): Map<string, string> {
  const votes = new Map<string, number>();
  for (const [b, a] of pairs) {
    const key = JSON.stringify([a.wire, b.wire]);
    votes.set(key, (votes.get(key) ?? 0) + 1);
  }
  const chosen = new Map<string, string>();
  const taken = new Set<string>();
  // On a tie the wire of the same name wins.
  const score = ([key, count]: [string, number]) => {
    const [a, b] = JSON.parse(key) as [string, string];
    return count * 2 + (a === b ? 1 : 0);
  };
  for (const [key] of [...votes].sort((x, y) => score(y) - score(x))) {
    const [a, b] = JSON.parse(key) as [string, string];
    if (chosen.has(b) || taken.has(a)) continue;
    chosen.set(b, a);
    taken.add(a);
  }
  return chosen;
}

export interface ElementDiff {
  before: Map<string, Mark>;
  after: Map<string, Mark>;
  /** One line for each change, for reading without colours. */
  notes: string[];
}

export function diffElements(old: Side, now: Side): ElementDiff {
  const [left, right] = [placed(old.rung), placed(now.rung)];
  const said = new Map<Placed, Map<string, string>>();
  for (const p of left) said.set(p, values(p.el, old.labels[p.el.id] ?? ""));
  for (const p of right) said.set(p, values(p.el, now.labels[p.el.id] ?? ""));
  const changes = (a: Placed, b: Placed) => differences(said.get(a)!, said.get(b)!);
  const related = (a: Placed, b: Placed) => typeFamily(a.el.type).includes(b.el.type);
  const sharesValue = (a: Placed, b: Placed) =>
    fieldsOf(a.el).some(({ key }) => fieldText(a.el, key) !== "" && fieldText(a.el, key) === fieldText(b.el, key));

  const pairs = pairUp(left, right, [
    (a, b) => a.el.id === b.el.id && related(a, b),
    (a, b) => related(a, b) && changes(a, b).length === 0,
    (a, b) => related(a, b) && sharesValue(a, b),
  ]);
  const same = wires(pairs);
  const stays = new Set<Placed>();
  for (const wire of new Set(right.map((p) => p.wire))) {
    const here = right.filter((b) => b.wire === wire && pairs.has(b) && pairs.get(b)!.wire === same.get(wire));
    const kept = inOrder(here.map((b) => left.indexOf(pairs.get(b)!)));
    here.forEach((b, i) => kept.has(i) && stays.add(b));
  }

  const result: ElementDiff = { before: new Map(), after: new Map(), notes: [] };
  const title = (p: Placed) => {
    const place = fieldsOf(p.el)[0];
    const at = place && (place.kind === "bit" || place.kind === "word") ? fieldText(p.el, place.key) : "";
    return [TYPE_NAMES()[p.el.type], at].filter(Boolean).join(" ");
  };
  const matched = new Set(pairs.values());
  for (const a of left) {
    if (matched.has(a)) continue;
    const text = t("Usunięto: {0}", title(a));
    result.before.set(a.el.id, { kind: "removed", text });
    result.notes.push(text);
  }
  for (const b of right) {
    const a = pairs.get(b);
    if (!a) {
      const text = t("Dodano: {0}", title(b));
      result.after.set(b.el.id, { kind: "added", text });
      result.notes.push(text);
      continue;
    }
    const differs = changes(a, b);
    if (!differs.length && stays.has(b)) continue;
    const text = differs.length ? `${title(b)}. ${differs.join("; ")}` : t("Przeniesiono: {0}", title(b));
    const mark: Mark = { kind: differs.length ? "changed" : "moved", text };
    result.before.set(a.el.id, mark);
    result.after.set(b.el.id, mark);
    result.notes.push(text);
  }
  return result;
}

/** The shape without ids and values: it differs also when only an empty branch came or went. */
export function shape(rung: Rung): string {
  const branch = (els: LadderElement[]) => els.length;
  return JSON.stringify([rung.or_branches.map(branch), rung.elements.map((n) => (n.type === "parallel" ? n.branches.map(branch) : 0))]);
}
