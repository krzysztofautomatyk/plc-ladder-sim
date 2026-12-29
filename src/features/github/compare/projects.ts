/** Two states of a project: their programs network by network, and their tags. */
import { t } from "../../../shared/i18n/index.svelte";
import { formatAddress } from "../../../shared/ladder/address/addressFormat";
import type { PlcProgramUnit, PlcSymbol, ProjectFile, Rung } from "../../../shared/types";
import { diffElements, inOrder, pairUp, shape, type Marks, type Side } from "./elements";

export type RowKind = "same" | "added" | "removed" | "changed" | "moved";

export interface Network {
  rung: Rung;
  number: number;
  marks: Marks;
}

/** One line of the comparison: the same network on both sides, or an empty place on one of them. */
export interface Row {
  key: string;
  kind: RowKind;
  before: Network | null;
  after: Network | null;
  notes: string[];
}

export interface ProgramDiff {
  key: string;
  name: string;
  kind: Exclude<RowKind, "moved">;
  before: PlcProgramUnit | null;
  after: PlcProgramUnit | null;
  rows: Row[];
  /** Name, description and calls: they are in no network. */
  notes: string[];
}

export interface TagDiff {
  key: string;
  kind: "added" | "removed" | "changed";
  before: PlcSymbol | null;
  after: PlcSymbol | null;
}

const NONE: Marks = new Map();

const labelsOf = (unit: PlcProgramUnit | null): Record<string, string> => {
  const all = Object.entries(unit?.program.metadata ?? {}).filter(([key]) => key.startsWith("lbl:"));
  return Object.fromEntries(all.map(([key, text]) => [key.slice(4), text]));
};

interface Compared {
  kind: "same" | "changed";
  before: Marks;
  after: Marks;
  notes: string[];
}

function compareNetworks(old: Side, now: Side): Compared {
  const { before, after, notes } = diffElements(old, now);
  const [a, b] = [old.rung, now.rung];
  if (!notes.length && shape(a) !== shape(b)) notes.push(t("Zmienił się układ gałęzi."));
  if (a.comment !== b.comment) notes.unshift(t("Komentarz: „{0}” → „{1}”", a.comment, b.comment));
  if (a.enabled !== b.enabled) notes.unshift(b.enabled ? t("Sieć została włączona.") : t("Sieć została wyłączona."));
  return { kind: notes.length ? "changed" : "same", before, after, notes };
}

/** Networks of both sides in one order: the one of the newer side, with a removed network where it used to be. */
export function diffNetworks(before: PlcProgramUnit | null, after: PlcProgramUnit | null): Row[] {
  const [oldLabels, newLabels] = [labelsOf(before), labelsOf(after)];
  const old = before?.program.rungs ?? [];
  const now = after?.program.rungs ?? [];
  const compare = (a: Rung, b: Rung) => compareNetworks({ rung: a, labels: oldLabels }, { rung: b, labels: newLabels });
  const size = (rung: Rung) => rung.or_branches.flat().length + rung.elements.reduce((n, e) => n + (e.type === "parallel" ? e.branches.flat().length : 1), 0);
  /** At least half of the elements are there on both sides. */
  const alike = (a: Rung, b: Rung) => {
    const { before: lost, after: got } = compare(a, b);
    const gone = [...lost.values()].filter((m) => m.kind === "removed").length;
    const come = [...got.values()].filter((m) => m.kind === "added").length;
    const [kept, most] = [size(a) - gone, Math.max(size(a), size(b))];
    return most > 0 && kept * 2 >= most && come * 2 <= most;
  };
  const pairs = pairUp(old, now, [(a, b) => a.id === b.id, (a, b) => compare(a, b).kind === "same", alike]);

  const paired = now.filter((b) => pairs.has(b));
  const kept = inOrder(paired.map((b) => old.indexOf(pairs.get(b)!)));
  const steady = new Set(paired.filter((_, i) => kept.has(i)));
  const place = (list: Rung[], rung: Rung, marks: Marks): Network => ({ rung, number: list.indexOf(rung) + 1, marks });

  const rows: Row[] = now.map((b) => {
    const a = pairs.get(b);
    if (!a) return { key: `+${b.id}`, kind: "added", before: null, after: place(now, b, NONE), notes: [] };
    const found = compare(a, b);
    const moved = !steady.has(b);
    const from = place(old, a, found.before);
    const to = place(now, b, found.after);
    const notes = moved ? [t("Przeniesiono z miejsca {0} na {1}.", from.number, to.number), ...found.notes] : found.notes;
    return { key: `=${b.id}`, kind: found.kind === "same" && moved ? "moved" : found.kind, before: from, after: to, notes };
  });
  const found = new Set(pairs.values());
  let at = 0;
  for (const a of old) {
    const row = rows.findIndex((r) => r.before?.rung === a);
    if (row >= 0) {
      if (steady.has(rows[row]!.after!.rung)) at = row + 1;
    } else if (!found.has(a)) {
      rows.splice(at, 0, { key: `-${a.id}`, kind: "removed", before: place(old, a, NONE), after: null, notes: [] });
      at += 1;
    }
  }
  return rows;
}

function programNotes(a: PlcProgramUnit, b: PlcProgramUnit, names: [Map<string, string>, Map<string, string>]): string[] {
  const calls = (unit: PlcProgramUnit, known: Map<string, string>) => unit.calls.map((id) => known.get(id) ?? id).join(", ") || "—";
  const [before, after] = [calls(a, names[0]), calls(b, names[1])];
  return [
    a.name !== b.name ? t("Nazwa: {0} → {1}", a.name, b.name) : "",
    a.description !== b.description ? t("Opis programu: „{0}” → „{1}”", a.description, b.description) : "",
    before !== after ? t("Wywołuje: {0} → {1}", before, after) : "",
  ].filter(Boolean);
}

/** All programs, in the order of the newer side; what is gone comes last. */
export function diffPrograms(before: ProjectFile | null, after: ProjectFile | null): ProgramDiff[] {
  const [old, now] = [before?.programs ?? [], after?.programs ?? []];
  const pairs = pairUp(old, now, [(a, b) => a.id === b.id, (a, b) => a.name === b.name]);
  const names: [Map<string, string>, Map<string, string>] = [new Map(old.map((p) => [p.id, p.name])), new Map(now.map((p) => [p.id, p.name]))];
  const one = (a: PlcProgramUnit | null, b: PlcProgramUnit | null): ProgramDiff => {
    const rows = diffNetworks(a, b);
    const notes = a && b ? programNotes(a, b, names) : [];
    const touched = notes.length > 0 || rows.some((r) => r.kind !== "same");
    const kind = !a ? "added" : !b ? "removed" : touched ? "changed" : "same";
    return { key: (b ?? a)!.id, name: (b ?? a)!.name, kind, before: a, after: b, rows, notes };
  };
  const found = new Set(pairs.values());
  return [...now.map((b) => one(pairs.get(b) ?? null, b)), ...old.filter((a) => !found.has(a)).map((a) => one(a, null))];
}

/** What the table shows of a tag. */
export const tagCells = (tag: PlcSymbol): string[] => [
  tag.name,
  formatAddress({ area: tag.area, index: tag.index }),
  tag.data_type.replace("_", "").toUpperCase(),
  tag.comment ?? "",
];

/** Only tags that differ. */
export function diffTags(before: ProjectFile | null, after: ProjectFile | null): TagDiff[] {
  const [old, now] = [before?.tags ?? [], after?.tags ?? []];
  const pairs = pairUp(old, now, [(a, b) => a.id === b.id, (a, b) => a.area === b.area && a.index === b.index]);
  const found = new Set(pairs.values());
  const text = (tag: PlcSymbol) => JSON.stringify([tagCells(tag), tag.siemens ?? null]);
  const all: TagDiff[] = [];
  now.forEach((b) => {
    const a = pairs.get(b) ?? null;
    if (!a || text(a) !== text(b)) all.push({ key: `=${b.id}`, kind: a ? "changed" : "added", before: a, after: b });
  });
  for (const a of old) if (!found.has(a)) all.push({ key: `-${a.id}`, kind: "removed", before: a, after: null });
  return all;
}
