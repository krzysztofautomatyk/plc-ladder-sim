/** One network in the other language: LAD as FBD and back. What can not be said there stays as it is. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import { COMPARES, isCoil, pinType, powerIn, powerOut } from "../model/instructions";
import { nextId } from "./ladEdit";
import { emit, grow, parse, type Elem, type Item, type Seq } from "./ladTree";

export type Converted = { graph: MirrorGraph } | { why: string };

type Term = { operand: string; not: boolean } | { wire: [number, string]; not: boolean };

export function toFbd(graph: MirrorGraph): Converted {
  const rungs = parse(graph);
  if (!rungs) return { why: t("Ta sieć nie jest zwykłą drabinką, więc nie da się jej pokazać w FBD.") };
  const parts: MirrorPart[] = [];
  const wires: MirrorGraph["wires"] = [];
  let id = nextId(graph);
  /** Writes a term to an input. */
  const feed = (part: MirrorPart, pin: string, term: Term): MirrorPart => {
    const negated = term.not ? [...(part.negated ?? []), pin] : part.negated;
    if ("wire" in term) {
      wires.push([...term.wire, part.id, pin]);
      return { ...part, negated, open: part.open?.filter((o) => o !== pin) };
    }
    return { ...part, negated, reads: { ...part.reads, [pin]: term.operand }, open: part.open?.filter((o) => o !== pin) };
  };
  const gate = (name: "A" | "O", terms: Term[]): Term => {
    if (terms.length === 1) return terms[0]!;
    let part: MirrorPart = { id: id++, name, card: terms.length };
    terms.forEach((term, i) => (part = feed(part, `in${i + 1}`, term)));
    parts.push(part);
    return { wire: [part.id, "out"], not: false };
  };
  const all = (terms: Term[]): Term => (terms.length ? gate("A", terms) : { operand: "TRUE", not: false });
  const items = (list: Item[], start: Term[]): Term[] => {
    let terms = start;
    for (const item of list) {
      if (item.kind === "par") {
        // A parallel branch that begins behind other logic is AND with what comes before.
        terms = [...terms, gate("O", item.branches.map((b) => all(items(b, []))))];
        continue;
      }
      const { part } = item;
      if (part.name === "Contact" && !part.call) {
        terms = [...terms, { operand: part.reads?.operand ?? "", not: !!part.negated?.includes("operand") }];
        continue;
      }
      if (part.name === "Not" && !part.call) {
        const now = all(terms);
        terms = [{ ...now, not: !now.not }];
        continue;
      }
      let next: MirrorPart = { ...part, open: part.open?.filter((o) => o !== item.into) };
      const test = [...COMPARES, "PContact", "NContact", "OK", "NotOk"].includes(part.name) && !part.call;
      if (!test && (terms.length || isCoil(part))) next = feed(next, item.into, all(terms));
      for (const [pin, side] of Object.entries(item.side)) next = feed(next, pin, all(items(side, [])));
      parts.push(next);
      const out: Term = { wire: [part.id, item.out], not: false };
      terms = test ? [...terms, out] : [out];
    }
    return terms;
  };
  const seq = (s: Seq, start: Term[]) => {
    let terms = items(s.items, start);
    if (s.tails.length > 1 && terms.length > 1) terms = [all(terms)];
    for (const tail of s.tails) seq(tail, terms);
  };
  for (const rung of rungs) seq(rung, []);
  const clean = parts.map((p) => {
    // An empty contact is an input that waits for an operand.
    const empty = Object.keys(p.reads ?? {}).filter((k) => p.reads![k] === "");
    if (!empty.length) return p;
    return { ...p, reads: Object.fromEntries(Object.entries(p.reads!).filter(([, v]) => v !== "")), open: [...(p.open ?? []), ...empty] };
  });
  return { graph: { ...graph, parts: clean, wires } };
}

export function toLad(graph: MirrorGraph): Converted {
  const parts = new Map(graph.parts.map((p) => [p.id, p]));
  let id = nextId(graph);
  const done = new Map<string, Item[]>();
  const fail = (why: string) => new Error(why);
  const NOT = (): Elem => {
    const part: MirrorPart = { id: id++, name: "Not" };
    return { kind: "elem", id: part.id, part, into: "in", out: "out", side: {} };
  };
  const hasBox = (items: Item[]): boolean => items.some((i) => (i.kind === "par" ? i.branches.some(hasBox) : !["Contact", "PContact", "NContact", ...COMPARES].includes(i.part.name)));

  /** The contacts and boxes that say what comes to an input. */
  function input(part: MirrorPart, pin: string): Item[] {
    const key = `${part.id}|${pin}`;
    const known = done.get(key);
    if (known) return known;
    const not = !!part.negated?.includes(pin);
    const wire = graph.wires.find(([, , to, into]) => to === part.id && into === pin);
    let items: Item[];
    if (wire) {
      const source = parts.get(wire[0]);
      items = source ? output(source, wire[1]) : [];
      if (not) items = [...items, NOT()];
    } else {
      const operand = part.reads?.[pin];
      const need = operand !== undefined || ["A", "O"].includes(part.name);
      if (operand?.toUpperCase() === "TRUE" && !not) items = [];
      else if (need) {
        const contact: MirrorPart = { id: id++, name: "Contact", ...(operand ? { reads: { operand } } : { open: ["operand"] }), ...(not ? { negated: ["operand"] } : {}) };
        items = [{ kind: "elem", id: contact.id, part: contact, into: "in", out: "out", side: {} }];
      } else items = [];
    }
    done.set(key, items);
    return items;
  }
  function output(part: MirrorPart, out: string): Item[] {
    const key = `${part.id}>`;
    const known = done.get(key);
    if (known) return known;
    if (part.writes?.out && ["A", "O"].includes(part.name) && !part.call) throw fail(t("Wyjście bramki zapisuje zmienną."));
    let items: Item[];
    if (part.name === "X" && !part.call) throw fail(t("Bramka XOR nie ma odpowiednika w LAD."));
    if (part.name === "A" && !part.call) {
      const ways = Array.from({ length: part.card ?? 2 }, (_, i) => input(part, `in${i + 1}`));
      const heavy = ways.filter(hasBox);
      if (heavy.length > 1) throw fail(t("Bramka & łączy dwa bloki, a na szczeblu mogą stać tylko jeden za drugim."));
      items = [...heavy.flat(), ...ways.filter((w) => !heavy.includes(w)).flat()];
    } else if (part.name === "O" && !part.call) {
      const branches = Array.from({ length: part.card ?? 2 }, (_, i) => input(part, `in${i + 1}`));
      if (branches.some(hasBox)) throw fail(t("Za bramką >=1 stoi blok, który nie może być w gałęzi równoległej."));
      items = [{ kind: "par", id: part.id, part: { id: part.id, name: "O", card: branches.length }, branches }];
    } else {
      const into = powerIn(part);
      const side: Elem["side"] = {};
      for (const [, , to, pin] of graph.wires) {
        if (to !== part.id || pin === into) continue;
        if (pinType(part, pin) !== "Bool") throw fail(t("Przewód niesie wartość, a nie bit; w LAD potrzebna jest zmienna."));
        side[pin] = input(part, pin);
      }
      const { [into]: _, ...reads } = part.reads ?? {};
      const negated = part.negated?.filter((n) => n !== into);
      const own = { ...part, reads, negated: negated?.length ? negated : undefined };
      items = [...input(part, into), { kind: "elem", id: part.id, part: own, into, out: out || powerOut(part), side }];
    }
    done.set(key, items);
    return items;
  }
  try {
    const rungs: Seq[] = [];
    const used = new Set(graph.wires.map(([from]) => from));
    for (const p of graph.parts) {
      if (used.has(p.id)) continue;
      const way = output(p, powerOut(p));
      if (way.length) grow(rungs, way);
    }
    const made = emit(rungs, graph);
    if (new Set(made.parts.map((p) => p.id)).size !== made.parts.length || !parse(made)) return { why: t("Jeden sygnał idzie tu w kilka miejsc, których drabinka nie połączy.") };
    return { graph: made };
  } catch (e) {
    return { why: e instanceof Error ? e.message : String(e) };
  }
}
