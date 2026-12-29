/**
 * Ready networks to insert: the built-in ones and those a person has saved. The
 * addresses in a template only hold places; `fillTemplate` puts real ones there.
 * The engine runs the built-in ones in a test (`ready_networks` in `engine.rs`).
 */
import type {
  Address,
  LadderElement,
  MemoryConfig,
  PlcProgramUnit,
  PlcSymbol,
  Rung,
} from "../types";
import { formatAddress } from "./address/addressFormat";
import { mapElement, mapRungs, operandsOf, wordKey } from "./address/addressMap";
import {
  fieldsOf,
  fieldText,
  readValue,
  symbolAt,
  TYPE_NAMES,
  type FieldContext,
  type NewTag,
} from "./elementFields";
import { freeIndex, takenIndexes } from "./address/freeAddress";
import { rungElements } from "./ladderPlace";
import readyNetworks from "./readyNetworks.json";

export interface LadderTemplate {
  id: string;
  name: string;
  note: string;
  rungs: Rung[];
  labels: Record<string, string>;
  /** What an address or a preset is for, by operand key or element id. */
  names: Record<string, string>;
}

/** One value to fill in before a template is inserted. */
export interface TemplateField {
  key: string;
  label: string;
  kind: "bit" | "word" | "time" | "count";
  text: string;
}

export const READY_NETWORKS = readyNetworks as unknown as LadderTemplate[];

/** Fields with what to begin with: an address as it is when nothing uses it, else a free one. */
export function templateFields(
  template: LadderTemplate,
  programs: PlcProgramUnit[],
  symbols: PlcSymbol[],
  memory: MemoryConfig,
): TemplateField[] {
  const taken = takenIndexes(programs, symbols);
  const fields = operandsOf(template.rungs).map(({ key, address, kind, double }): TemplateField => {
    const { area, index } = address;
    const occupied = taken[area].has(index) || (double && taken[area].has(index + 1));
    const free = occupied ? freeIndex(area, taken, memory, 0, double) : index;
    if (free !== null) taken[area].add(free);
    if (free !== null && double) taken[area].add(free + 1);
    return {
      key,
      label: template.names[key] ?? formatAddress(address),
      kind,
      text: formatAddress({ area, index: free ?? index }),
    };
  });
  for (const el of template.rungs.flatMap(rungElements)) {
    const preset = fieldsOf(el.type).find((f) => f.kind === "time" || f.kind === "count");
    if (!preset) continue;
    fields.push({
      key: el.id,
      label: template.names[el.id] ?? `${preset.label}, ${TYPE_NAMES()[el.type]}`,
      kind: preset.kind as "time" | "count",
      text: fieldText(el, preset.key),
    });
  }
  return fields;
}

export interface FilledTemplate {
  rungs: Rung[];
  errors: Record<string, string>;
  tags: NewTag[];
}

/** Puts the typed values in. A refused one keeps its place and has a text in `errors`. */
export function fillTemplate(
  template: LadderTemplate,
  fields: TemplateField[],
  ctx: FieldContext,
): FilledTemplate {
  const errors: Record<string, string> = {};
  const tags: NewTag[] = [];
  const addresses = new Map<string, Address>();
  const presets = new Map<string, number>();
  for (const f of fields) {
    const symbols = [...ctx.symbols, ...tags.map((t) => ({ ...t.address, name: t.name }) as unknown as PlcSymbol)];
    const read = readValue(f, f.text, { ...ctx, symbols });
    if ("error" in read) errors[f.key] = read.error;
    else if (f.kind === "time" || f.kind === "count") presets.set(f.key, read.value as number);
    else {
      addresses.set(f.key, read.value as Address);
      if (read.tag) tags.push(read.tag);
    }
  }
  const place = (a: Address): Address => {
    const to = addresses.get(wordKey(a));
    return !to ? a : a.bit != null && to.bit == null ? { ...to, bit: a.bit } : to;
  };
  const rungs = mapRungs(template.rungs, (el) => {
    const out = mapElement(el, { address: place }) as unknown as Record<string, unknown>;
    const preset = presets.get(el.id);
    const key = preset === undefined ? undefined : fieldsOf(el.type).find((f) => f.kind === "time" || f.kind === "count")?.key;
    if (key) out[key] = preset;
    return out as unknown as LadderElement;
  });
  return { rungs, errors, tags };
}

/** A template from networks of the program; tags name its addresses. */
export function makeTemplate(
  id: string,
  name: string,
  rungs: Rung[],
  labels: Record<string, string>,
  symbols: PlcSymbol[],
): LadderTemplate {
  const names: Record<string, string> = {};
  for (const { key, address } of operandsOf(rungs)) {
    const tag = symbolAt(symbols, address);
    if (tag) names[key] = [tag.name, tag.comment].filter(Boolean).join(" · ").slice(0, 60);
  }
  return { id, name, note: "", rungs, labels, names };
}

const isText = (x: unknown): x is string => typeof x === "string";
const texts = (x: unknown): Record<string, string> =>
  Object.fromEntries(Object.entries((x && typeof x === "object" ? x : {}) as object).filter(([, v]) => isText(v)));

/** Saved templates from a file; whatever cannot be drawn is left out. */
export function parseTemplates(raw: unknown): LadderTemplate[] {
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((t): LadderTemplate[] => {
    if (!t || !isText(t.id) || !isText(t.name) || !Array.isArray(t.rungs)) return [];
    try {
      const rungs = t.rungs as Rung[];
      const known = rungs.every(
        (r) => isText(r.id) && isText(r.comment) && rungElements(r).every((e) => isText(e.id) && e.type in TYPE_NAMES()),
      );
      if (!known || rungs.length === 0) return [];
      // Reads every address once: a broken one throws here and not in the dialog.
      operandsOf(rungs);
      return [{ id: t.id, name: t.name, note: isText(t.note) ? t.note : "", rungs, labels: texts(t.labels), names: texts(t.names) }];
    } catch {
      return [];
    }
  });
}
