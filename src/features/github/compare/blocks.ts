/** A block of an S7 program on both sides: its interface, tags, networks and sequence. */
import { t } from "../../../shared/i18n/index.svelte";
import type { GithubBlock, GithubKind } from "../../../shared/types/github";
import type { MirrorBody, MirrorGraph, MirrorMember, MirrorNet, MirrorPart, MirrorSequence } from "../../../shared/types/mirror";
import { pairUp } from "./elements";
import { aligned, diffLines, type LineRow } from "./lines";

export type Say = (text: string | undefined) => string;
export type PartMarks = ReadonlyMap<number, GithubKind>;

export interface NetSide {
  net: MirrorNet;
  number: number;
  marks: PartMarks;
}
export interface NetRow {
  key: string;
  kind: "same" | GithubKind;
  before: NetSide | null;
  after: NetSide | null;
  /** Of STL and SCL. */
  lines: LineRow[] | null;
  notes: string[];
}
export interface CellRow {
  key: string;
  kind: GithubKind;
  before: string[] | null;
  after: string[] | null;
}
export interface BlockDiff {
  key: string;
  name: string;
  kind: GithubKind;
  language: string;
  notes: string[];
  members: CellRow[];
  tags: CellRow[];
  rows: NetRow[];
  sequence: { before: MirrorSequence | null; after: MirrorSequence | null; marked: ReadonlySet<string>; notes: string[] } | null;
}

const kindOf = (a: unknown, b: unknown): GithubKind => (a === null || a === undefined ? "added" : b === null || b === undefined ? "removed" : "changed");

/** What stands at a part, without its number. */
const partText = (p: MirrorPart) => JSON.stringify([p.name, p.call, p.instance, p.choices ?? [], [...(p.negated ?? [])].sort(), Object.entries(p.reads ?? {}).sort(), Object.entries(p.writes ?? {}).sort()]);
/** `Contact "Start"`, for one line of text. */
function partName(p: MirrorPart): string {
  const at = [p.instance, ...Object.values(p.reads ?? {}), ...Object.values(p.writes ?? {}).flat()].filter(Boolean);
  const name = { O: "OR", A: "AND", X: "XOR" }[p.name] ?? p.name;
  return [name, at.join(", "), p.negated?.length ? t("(zanegowany)") : ""].filter(Boolean).join(" ");
}

function diffGraphs(a: MirrorGraph | undefined, b: MirrorGraph | undefined) {
  const [before, after] = [new Map<number, GithubKind>(), new Map<number, GithubKind>()];
  const notes: string[] = [];
  const [old, now] = [a?.parts ?? [], b?.parts ?? []];
  const pairs = pairUp(old, now, [
    (x, y) => x.id === y.id && partText(x) === partText(y),
    (x, y) => partText(x) === partText(y),
    (x, y) => x.id === y.id && x.name === y.name,
    (x, y) => x.id === y.id,
  ]);
  const found = new Set(pairs.values());
  for (const x of old) {
    if (found.has(x)) continue;
    before.set(x.id, "removed");
    notes.push(t("Usunięto: {0}", partName(x)));
  }
  for (const y of now) {
    const x = pairs.get(y);
    if (!x) {
      after.set(y.id, "added");
      notes.push(t("Dodano: {0}", partName(y)));
    } else if (partText(x) !== partText(y)) {
      before.set(x.id, "changed");
      after.set(y.id, "changed");
      notes.push(`${partName(x)} → ${partName(y)}`);
    }
  }
  if (!notes.length && JSON.stringify([a?.wires, a?.labels]) !== JSON.stringify([b?.wires, b?.labels])) notes.push(t("Zmieniły się połączenia."));
  return { before, after, notes };
}

const isDrawn = (net: MirrorNet | undefined) => !!net?.graph?.parts.length;

function diffNets(before: MirrorNet[], after: MirrorNet[], say: Say): NetRow[] {
  const text = (net: MirrorNet) => JSON.stringify([net.title, net.comment, net.language, net.graph ?? null, net.text ?? null]);
  return aligned(before.map(text), after.map(text)).map(([i, k]): NetRow => {
    const [a, b] = [i === null ? undefined : before[i], k === null ? undefined : after[k]];
    const same = !!a && !!b && text(a) === text(b);
    const kind = same ? "same" : kindOf(a, b);
    const graphs = kind === "changed" ? diffGraphs(a?.graph, b?.graph) : { before: new Map(), after: new Map(), notes: [] as string[] };
    const notes = [...graphs.notes];
    if (kind === "changed" && a && b) {
      if (a.comment !== b.comment) notes.unshift(t("Komentarz: „{0}” → „{1}”", say(a.comment), say(b.comment)));
      if (a.title !== b.title) notes.unshift(t("Tytuł: „{0}” → „{1}”", say(a.title), say(b.title)));
      if (a.language !== b.language) notes.unshift(t("Język: {0} → {1}", a.language, b.language));
    }
    const side = (net: MirrorNet | undefined, at: number | null, marks: PartMarks): NetSide | null => (net ? { net, number: at! + 1, marks } : null);
    const code = !isDrawn(a) && !isDrawn(b) && (a?.text !== undefined || b?.text !== undefined);
    return {
      key: `${i ?? "-"}|${k ?? "-"}`,
      kind,
      before: side(a, i, graphs.before),
      after: side(b, k, graphs.after),
      lines: code ? diffLines(a?.text ?? "", b?.text ?? "") : null,
      notes,
    };
  });
}

/** Members with their whole path, one line each. */
function flat(body: MirrorBody | undefined, say: Say): Map<string, string[]> {
  const all = new Map<string, string[]>();
  const walk = (members: MirrorMember[], path: string) => {
    for (const m of members) {
      const name = path ? `${path}.${m.name}` : m.name;
      const [section, ...rest] = name.split("\u0000");
      const more = [m.retain ? "Retain" : "", m.setpoint ? "Setpoint" : "", m.no ? `HMI −${m.no}` : ""].filter(Boolean).join(", ");
      all.set(name, [section!, rest.join(""), m.type, [m.start ?? "", ...(m.elements ?? []).map(([at, value]) => `[${at}] ${value}`)].filter(Boolean).join("; "), [say(m.comment), more].filter(Boolean).join(" · ")]);
      if (m.members) walk(m.members, name);
    }
  };
  for (const s of body?.sections ?? []) walk(s.members.map((m) => ({ ...m, name: `${s.name}\u0000${m.name}` })), "");
  return all;
}

function diffCells(before: Map<string, string[]>, after: Map<string, string[]>): CellRow[] {
  const out: CellRow[] = [];
  for (const [key, now] of after) {
    const old = before.get(key) ?? null;
    if (JSON.stringify(old) !== JSON.stringify(now)) out.push({ key, kind: kindOf(old, now), before: old, after: now });
  }
  for (const [key, old] of before) if (!after.has(key)) out.push({ key, kind: "removed", before: old, after: null });
  return out;
}

const tagsOf = (body: MirrorBody | undefined, say: Say) => new Map((body?.tags ?? []).map((tag): [string, string[]] => [tag.name, [tag.name, tag.address, tag.type, say(tag.comment)]]));

function diffSequence(a: MirrorSequence | undefined, b: MirrorSequence | undefined): BlockDiff["sequence"] {
  if (JSON.stringify(a ?? null) === JSON.stringify(b ?? null)) return null;
  const marked = new Set<string>();
  const notes: string[] = [];
  const compare = <T extends { number: number; name: string }>(sign: string, old: T[], now: T[], more: (x: T, y: T) => string[]) => {
    for (const n of [...new Set([...old, ...now].map((x) => x.number))].sort((x, y) => x - y)) {
      const [x, y] = [old.find((s) => s.number === n), now.find((s) => s.number === n)];
      if (JSON.stringify(x) === JSON.stringify(y)) continue;
      marked.add(`${sign}${n}`);
      const name = `${sign}${n} ${(y ?? x)!.name}`;
      if (!x) notes.push(t("Dodano: {0}", name));
      else if (!y) notes.push(t("Usunięto: {0}", name));
      else {
        const said = [...(x.name !== y.name ? [t("Nazwa: {0} → {1}", x.name, y.name)] : []), ...more(x, y)];
        notes.push(`${name}: ${said.join("; ") || t("zmienił się warunek")}`);
      }
    }
  };
  const actions = (s: MirrorSequence["steps"][number]) => s.actions.map(([head, text]) => `${head} ${text}`.trim());
  compare("S", a?.steps ?? [], b?.steps ?? [], (x, y) => {
    const [old, now] = [actions(x), actions(y)];
    const graphs = x.conditions.map(([kind, graph], i) => ({ kind, notes: diffGraphs(graph, y.conditions[i]?.[1]).notes }));
    return [...old.filter((l) => !now.includes(l)).map((l) => `− ${l}`), ...now.filter((l) => !old.includes(l)).map((l) => `+ ${l}`), ...graphs.filter((g) => g.notes.length).map((g) => `${g.kind}: ${g.notes.join(", ")}`)];
  });
  compare("T", a?.transitions ?? [], b?.transitions ?? [], (x, y) => diffGraphs(x.graph ?? undefined, y.graph ?? undefined).notes);
  if (!notes.length) notes.push(t("Zmieniły się połączenia."));
  return { before: a ?? null, after: b ?? null, marked, notes };
}

export function diffBlock(pair: GithubBlock, say: Say): BlockDiff {
  const [a, b] = [pair.before?.body, pair.after?.body];
  const [old, now] = [pair.before, pair.after];
  const notes: string[] = [];
  if (old && now) {
    if (old.number !== now.number) notes.push(t("Numer: {0} → {1}", old.number, now.number));
    if (old.group !== now.group) notes.push(t("Folder: {0} → {1}", old.group || "—", now.group || "—"));
    if ((old.language ?? "") !== (now.language ?? "")) notes.push(t("Język: {0} → {1}", old.language ?? "—", now.language ?? "—"));
    if (a?.title !== b?.title) notes.push(t("Tytuł: „{0}” → „{1}”", say(a?.title), say(b?.title)));
    if (a?.comment !== b?.comment) notes.push(t("Komentarz: „{0}” → „{1}”", say(a?.comment), say(b?.comment)));
    const facts = [...new Set([...Object.keys(a?.facts ?? {}), ...Object.keys(b?.facts ?? {})])];
    for (const f of facts) if (a?.facts[f] !== b?.facts[f]) notes.push(`${f}: ${a?.facts[f] ?? "—"} → ${b?.facts[f] ?? "—"}`);
  }
  return {
    key: `block:${(now ?? old)!.kind}|${pair.name}`,
    name: pair.name,
    kind: pair.kind,
    language: (now ?? old)!.language ?? "",
    notes,
    members: diffCells(flat(a, say), flat(b, say)),
    tags: diffCells(tagsOf(a, say), tagsOf(b, say)),
    rows: diffNets(a?.networks ?? [], b?.networks ?? [], say),
    sequence: diffSequence(a?.sequence, b?.sequence),
  };
}

/** How many places of a block differ, for the list. */
export const countOf = (d: BlockDiff): number => d.rows.filter((r) => r.kind !== "same").length + d.members.length + d.tags.length + (d.sequence ? 1 : 0);
