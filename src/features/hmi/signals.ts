/** What the drawing makes of the signals of a project, without side effects. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { PlantPlan } from "../sim7/plant";
import { isAssumed, same } from "../sim7/signals";
import type { S7Effects, S7Reading, S7Signal } from "../../shared/types/s7";
import { CELL, freeId, HEAD, MOST, snap } from "./hmi";
import type { Hmi, HmiItem, Mark } from "./types";

export const keyOf = (name: string) => name.trim().toLowerCase();
export const plain = (name: string) => name.trim().replace(/^"|"$/g, "");

export const WHAT = perLanguage((): Record<string, string> => ({
  estop: t("wyłącznik awaryjny"),
  rope: t("linka bezpieczeństwa"),
  enabling: t("przycisk zezwalający"),
  curtain: t("kurtyna świetlna"),
  bypass: t("obejście (muting)"),
  gate: t("osłona lub bramka"),
  sto: t("bezpieczne odłączenie momentu (STO)"),
  power: t("zasilanie obwodu safety"),
  status: t("stan modułu F"),
}));
export const SHAPES = perLanguage((): Record<S7Signal["shape"], string> => ({ input: t("wejście"), output: t("wyjście"), value: t("wartość"), net: "komunikacja" }));

/** How sure it is that a signal is about safety. */
export type Sure = "" | "config" | "name" | "confirmed" | "stale";
export const SURE = perLanguage((): Record<Sure, string> => ({
  "": "",
  config: t("z konfiguracji sprzętu (moduł F)"),
  name: t("przypuszczalnie, tylko z nazwy lub opisu"),
  confirmed: t("potwierdzone przez człowieka"),
  stale: t("potwierdzone dla innego adresu, sprawdź ponownie"),
}));

export function sureOf(signal: S7Signal | undefined, mark: Mark | undefined): Sure {
  const said = mark?.confirmed?.trim();
  if (said) return said.endsWith(` ${signal?.address ?? "?"}`) ? "confirmed" : "stale";
  return signal?.safety ?? "";
}
export const confirmation = (signal: S7Signal, day: Date) => `${day.toISOString().slice(0, 10)} ${signal.address}`;

export type Layer = "safety" | S7Signal["shape"];
export const LAYERS = perLanguage((): [Layer, string][] => [
  ["safety", "Safety"],
  ["input", t("Wejścia")],
  ["output", t("Wyjścia")],
  ["value", t("Wartości")],
  ["net", t("Komunikacja")],
]);
export const layerOf = (signal: S7Signal | undefined, sure: Sure): Layer => (sure ? "safety" : (signal?.shape ?? "input"));

/** What is unusual about a signal now, in words. */
export function unusual(signal: S7Signal | undefined, one: S7Reading | null, two: S7Reading | null, start: string | undefined): string[] {
  const out: string[] = [];
  if (one?.forced || two?.forced) out.push("wymuszony");
  if (one && two && one.value !== two.value) out.push(t("kanały mają różne wartości"));
  if (one && signal?.safety === "config" && one.type === "Bool") {
    const low = one.value === "FALSE" || two?.value === "FALSE";
    if (low && ["estop", "rope", "curtain", "gate"].includes(signal.what)) out.push(t("wejście safety ma 0 (przy styku rozwiernym: obwód otwarty)"));
    if (low && signal.what === "sto") out.push(t("moment odłączony"));
    if (one.value === "TRUE" && signal.what === "bypass") out.push(t("obejście włączone"));
  }
  if (one && start !== undefined && !same(one.value, start)) out.push(t("inna wartość niż początkowa ({0})", start));
  return out;
}

export interface Given {
  value: string;
  assumed: boolean;
}
/** Values from the beginning, by the key of the variable. */
export const givenOf = (plan: PlantPlan | null): Map<string, Given> => new Map((plan?.initial ?? []).map((i) => [keyOf(i.to), { value: i.value, assumed: isAssumed(i) }]));

export interface Spot {
  screen: string;
  item: string;
  mark: Mark;
}
/** Where the signals are, both channels. */
export function spotsOf(hmi: Hmi): Map<string, Spot> {
  const all = new Map<string, Spot>();
  for (const s of hmi.screens ?? [])
    for (const i of s.items ?? [])
      for (const mark of i.signals ?? []) for (const name of [mark.to, mark.second]) if (name && !all.has(keyOf(name))) all.set(keyOf(name), { screen: s.id, item: i.id, mark });
  return all;
}

export function matching(all: S7Signal[], search: string): S7Signal[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  return all.filter((s) => {
    const text = `${s.name} ${s.second} ${s.address} ${s.comment} ${s.device} ${WHAT()[s.what] ?? ""}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

/** Signals without a place by the device they belong to. */
export function byDevice(all: S7Signal[]): { name: string; signals: S7Signal[] }[] {
  const out = new Map<string, S7Signal[]>();
  for (const s of all) {
    const key = s.unit || s.device || t("Inne");
    const there = out.get(key);
    if (there) there.push(s);
    else out.set(key, [s]);
  }
  return [...out].map(([name, signals]) => ({ name, signals })).sort((a, b) => a.name.localeCompare(b.name, "pl", { numeric: true }));
}

/** How far the name of every group may go: up to the next group beside it. */
export function rooms(items: HmiItem[]): Map<string, number> {
  const all = items.filter((i) => i.kind === "signals").sort((a, b) => a.x - b.x);
  return new Map(all.map((i, n) => [i.id, (all.slice(n + 1).find((o) => o.x > i.x && Math.abs(o.y - i.y) < HEAD)?.x ?? Infinity) - i.x]));
}

/** The end of a name tells more than its beginning, which many have in common. */
export function fitting(name: string, room: number): string {
  const most = Math.max(2, Math.floor((room - 4) / 6.6));
  return name.length <= most ? name : `…${name.slice(1 - most)}`;
}

export const markOf = (s: S7Signal): Mark => (s.second ? { to: s.name, second: s.second } : { to: s.name });

/** Puts signals onto a screen: into the group under the pointer, or into a new one there. */
export function dropped(items: HmiItem[], signals: S7Signal[], label: string, at: [number, number], over: string | null): HmiItem[] {
  const marks = signals.map(markOf);
  const goal = items.find((i) => i.id === over && i.kind === "signals");
  if (goal && (goal.signals?.length ?? 0) + marks.length <= MOST.group) {
    return items.map((i) => (i === goal ? { ...i, signals: [...(i.signals ?? []), ...marks] } : i));
  }
  const out = [...items];
  let [x, y] = [snap(at[0]), snap(at[1])];
  for (let n = 0; n < marks.length; n += MOST.group) {
    const part = marks.slice(n, n + MOST.group);
    const columns = part.length <= 4 ? part.length : part.length <= 12 ? 4 : part.length <= 24 ? 6 : 10;
    out.push({ id: freeId("grupa", out.map((i) => i.id)), kind: "signals", x, y, label, columns, signals: part });
    y += HEAD + Math.ceil(part.length / columns) * CELL + 10;
  }
  return out;
}

// ---------------------------------------------------------------------------
// What a contact of the safety circuit stops
// ---------------------------------------------------------------------------

/** A name without its channel: `"DB"."07SH1"` and `"07SH1_1"` are both `07sh1`.
 * Some projects write the number of the line twice in front: `112112AS1` is `112AS1`. */
export function stemOf(name: string): string {
  const parts = name.match(/"[^"]*"|[^."]+/g) ?? [name];
  return plain(parts.at(-1) ?? name).toLowerCase().replace(/^_+/, "").replace(/_[12]$/, "").replace(/^(\d{2,})\1/, "$1");
}

/** The signal that a contact of the circuit comes from. `sure`: it is the very tag. */
export function linked(source: string, all: S7Signal[]): { signal: S7Signal; sure: boolean } | null {
  const key = keyOf(source);
  const exact = all.find((s) => keyOf(s.name) === key || keyOf(s.second) === key);
  if (exact) return { signal: exact, sure: true };
  const stem = stemOf(source);
  if (stem.length < 5) return null;
  const found = all.filter((s) => s.safety && stemOf(s.name) === stem);
  return found.length === 1 ? { signal: found[0]!, sure: false } : null;
}

export interface Zone {
  drives: string[];
  sources: S7Effects["sources"];
}
/** Contacts that stop the same drives make a zone; the widest one comes first. */
export function zonesOf(effects: S7Effects | null): Zone[] {
  const out = new Map<string, Zone>();
  for (const s of effects?.sources ?? []) {
    if (!s.drives.length) continue;
    const key = [...s.drives].sort().join("|");
    const there = out.get(key);
    if (there) there.sources.push(s);
    else out.set(key, { drives: s.drives, sources: [s] });
  }
  return [...out.values()].sort((a, b) => b.drives.length - a.drives.length);
}

/** Whether a signal is the torque of a drive. */
export const ofDriveSignal = (signal: S7Signal | undefined, drive: string): boolean =>
  signal?.what === "sto" && !!drive && plain(signal.name).toLowerCase().startsWith(drive.toLowerCase());

/** How a guess about the drives that stop compares with what the trial has shown. */
export function judged(guess: Set<string>, real: string[]): { hit: string[]; missed: string[]; extra: string[] } {
  return { hit: real.filter((d) => guess.has(d)), missed: real.filter((d) => !guess.has(d)), extra: [...guess].filter((d) => !real.includes(d)) };
}
