/**
 * Copies of networks on the next addresses: motor 1 made by hand, motors 2 to 5
 * from it. Each address has a step; step 0 is one address for all copies.
 */
import { t } from "../i18n/index.svelte";
import type { Address, MemoryConfig, PlcProgramUnit, PlcSymbol, Rung } from "../types";
import { formatAddress } from "./address/addressFormat";
import { mapElement, mapRungs, operandsOf, wordKey, type Operand } from "./address/addressMap";
import { addressError, symbolAt, TAG_NAME_LENGTH, tagSymbol } from "./elementFields";
import { takenIndexes } from "./address/freeAddress";
import {
  freshNetworks,
  takenInstances,
  type Pasted,
} from "./ladderClipboard";

export const MAX_COPIES = 20;

export type Steps = Record<string, number>;

/** The next name in a row: "Start1" → "Start2", "Pompa" → "Pompa_2". */
export function nextText(text: string, by: number): string {
  const at = text.match(/^(.*?)(\d+)$/s) ?? text.match(/^(.*?\p{L}[\s_]?)(\d+)(?![\p{L}\d.,])/su);
  if (!at) return text;
  const [, head, digits] = at;
  const next = String(Number(digits) + by).padStart(digits!.length, "0");
  return head + next + text.slice(head!.length + digits!.length);
}

function nextName(name: string, by: number, taken: Set<string>): string {
  for (let k = by; ; k++) {
    let next = nextText(name, k);
    if (next === name) next = `${name.slice(0, TAG_NAME_LENGTH - `_${k + 1}`.length)}_${k + 1}`;
    if (next.length > TAG_NAME_LENGTH) {
      const digits = next.match(/\d+$/)?.[0] ?? "";
      next = next.slice(0, TAG_NAME_LENGTH - digits.length) + digits;
    }
    if (!taken.has(next.toLowerCase())) return next;
  }
}

const indexesOf = ({ address, double }: Operand) => (double ? [address.index, address.index + 1] : [address.index]);

/**
 * Steps to begin with. An address that other networks use too and that these only
 * read, such as an emergency stop, is common. The rest of an area moves together
 * by the smallest step that leads to unused addresses.
 */
export function suggestSteps(
  rungs: Rung[],
  copies: number,
  programs: PlcProgramUnit[],
  memory: MemoryConfig,
): Steps {
  const ids = new Set(rungs.map((r) => r.id));
  const others = programs.map((p) => ({
    ...p,
    program: { ...p.program, rungs: p.program.rungs.filter((r) => !ids.has(r.id)) },
  }));
  const elsewhere = takenIndexes(others, []);
  const operands = operandsOf(rungs);
  const steps: Steps = {};
  const areas = new Map<string, Operand[]>();
  for (const o of operands) {
    steps[o.key] = 0;
    if (!o.written && elsewhere[o.address.area].has(o.address.index)) continue;
    areas.set(o.address.area, [...(areas.get(o.address.area) ?? []), o]);
  }
  for (const group of areas.values()) {
    const { area } = group[0]!.address;
    const used = new Set([...elsewhere[area], ...group.flatMap(indexesOf)]);
    const fits = (step: number) => {
      const seen = new Set<number>();
      return group.flatMap(indexesOf).every((first) => {
        for (let k = 1; k <= copies; k++) {
          const index = first + step * k;
          if (used.has(index) || seen.has(index)) return false;
          if (addressError({ area, index }, "word", memory)) return false;
          seen.add(index);
        }
        return true;
      });
    };
    let step = 1;
    while (step < 500 && !fits(step)) step += 1;
    // Nothing fits: the plan says why.
    if (step === 500) step = group.length;
    for (const o of group) steps[o.key] = step;
  }
  return steps;
}

export interface CopyPlan {
  /** Addresses of each operand, one per copy. */
  targets: Record<string, string[]>;
  /** One line per problem that stops the copying. */
  errors: string[];
  notes: string[];
  copies: { rungs: Rung[]; labels: Record<string, string> }[];
  /** New tags for the new addresses, named after the tags of the original. */
  tags: PlcSymbol[];
}

export function planCopies(
  source: { rungs: Rung[]; labels: Record<string, string> },
  copies: number,
  steps: Steps,
  withTags: boolean,
  programs: PlcProgramUnit[],
  symbols: PlcSymbol[],
  memory: MemoryConfig,
): CopyPlan {
  const operands = operandsOf(source.rungs);
  const plan: CopyPlan = { targets: {}, errors: [], notes: [], copies: [], tags: [] };
  const taken = takenIndexes(programs, []);
  const names = new Set(symbols.map((s) => s.name.toLowerCase()));
  const made = new Map<string, string>();
  const collisions: string[] = [];

  for (const o of operands) {
    const step = steps[o.key] ?? 0;
    const row: string[] = [];
    for (let k = 1; k <= copies; k++) {
      const address: Address = { ...o.address, index: o.address.index + step * k };
      const text = formatAddress(address);
      row.push(text);
      if (step === 0) continue;
      const error = addressError(address, "word", memory);
      if (error && !plan.errors.includes(error)) plan.errors.push(error);
      const twice = made.get(text);
      if (twice && twice !== o.key) collisions.push(text);
      else if (taken[address.area].has(address.index)) collisions.push(text);
      made.set(text, o.key);
    }
    plan.targets[o.key] = row;
  }
  if (collisions.length) {
    const all = [...new Set(collisions)];
    plan.notes.push(t("Te adresy są już zajęte: {0}{1}.", all.slice(0, 8).join(", "), all.length > 8 ? "…" : ""));
  }
  if (operands.length && operands.every((o) => !steps[o.key])) {
    plan.notes.push(t("Wszystkie adresy są wspólne, więc kopie będą robić to samo, co oryginał."));
  }

  for (let k = 1; k <= copies; k++) {
    const shift = (a: Address): Address => ({ ...a, index: a.index + (steps[wordKey(a)] ?? 0) * k });
    const rungs = mapRungs(source.rungs, (el) => mapElement(el, { address: shift })).map((r) => {
      const comment = nextText(r.comment, k);
      return { ...r, comment: r.comment && comment === r.comment ? `${comment} (${k + 1})` : comment };
    });
    const labels = Object.fromEntries(
      Object.entries(source.labels).map(([id, text]) => [id, nextText(text, k).slice(0, TAG_NAME_LENGTH)]),
    );
    plan.copies.push({ rungs, labels });
    if (!withTags) continue;
    for (const o of operands) {
      const tag = symbolAt(symbols, o.address);
      const address = shift(o.address);
      if (!tag || !steps[o.key] || symbolAt(symbols, address)) continue;
      if (plan.tags.some((t) => wordKey(t) === wordKey(address))) continue;
      const name = nextName(tag.name, k, names);
      names.add(name.toLowerCase());
      plan.tags.push({
        ...tagSymbol({ address, name }),
        data_type: tag.data_type,
        comment: nextText(tag.comment, k),
      });
    }
  }
  return plan;
}

/** The copies ready to insert, with their own ids and timer numbers. */
export function makeCopies(plan: CopyPlan, programs: PlcProgramUnit[]): Pasted<Rung[]> {
  const taken = takenInstances(programs);
  const out: Pasted<Rung[]> = { content: [], labels: {}, renumbered: [] };
  for (const { rungs, labels } of plan.copies) {
    const one = freshNetworks(rungs, labels, programs, taken);
    out.content.push(...one.content);
    Object.assign(out.labels, one.labels);
    out.renumbered.push(...one.renumbered);
  }
  return out;
}
