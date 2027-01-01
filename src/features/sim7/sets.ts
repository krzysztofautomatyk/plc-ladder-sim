/** Sets of values that one button writes: what they would do and what they have done. No side effects. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { PlantPlan, PlantProblem, PlantSet, PlantSetValue } from "./plant";
import { isAssumed, same } from "./signals";
import type { S7Reading, S7Refusal, S7Signal } from "../../shared/types/s7";

/** As `src-tauri/src/s7/plant.rs` has them. */
export const MOST_SETS = 20;
export const MOST_VALUES = 100;

const key = (name: string) => name.trim().toLowerCase();

const PREFIX: Record<string, string> = { Time: "T#", LTime: "LT#", S5Time: "S5T#", Date: "D#", Time_Of_Day: "TOD#", LTime_Of_Day: "LTOD#" };
/** A value as somebody types it and as the simulator shows it: `2s` and `T#2s`, `ab` and `'ab'`. */
function spelt(text: string, type: string): string {
  const t = text.trim();
  if (/^W?String/i.test(type)) return t.replace(/^'([\s\S]*)'$/, "$1");
  const prefix = PREFIX[type];
  if (prefix) return (t.includes("#") ? t : prefix + t).toUpperCase().replaceAll("_", "").replace(/^TIME#/, "T#");
  const hex = /^16#([\dA-F_]+)$/i.exec(t);
  if (hex) return String(BigInt(`0x${hex[1]!.replaceAll("_", "")}`));
  return /^-?\d+,\d+$/.test(t) ? t.replace(",", ".") : t;
}
export const equal = (a: string, b: string, type: string): boolean => {
  const [x, y] = [spelt(a, type), spelt(b, type)];
  return x === y || (!/String/i.test(type) && same(x, y));
};

export type RowState = "unknown" | "missing" | "value" | "forced" | "twice" | "changes" | "same" | "driven" | "done" | "gone";
export const ROWS = perLanguage((): Record<RowState, string> => ({
  unknown: "",
  missing: t("nie ma jej w programie"),
  value: t("ta wartość nie pasuje do typu"),
  forced: t("wymuszona: najpierw ją zwolnij"),
  twice: t("ta sama zmienna jest wpisana dwa razy"),
  changes: t("zmieni się"),
  same: t("bez zmian"),
  driven: t("instalacja nadpisze ją w następnym cyklu"),
  done: t("ustawiono"),
  gone: t("ustawiono, ale ma już inną wartość"),
}));
/** With one of these nothing of the set is written. */
const STOPS: RowState[] = ["missing", "value", "forced", "twice"];
export const stops = (state: RowState): boolean => STOPS.includes(state);

export interface Done {
  id: string;
  /** What the simulator showed right after the click, by variable. */
  after: Map<string, string>;
  scans: number;
}

export interface Now {
  on: boolean;
  /** undefined: not read yet; null: the program does not have it. */
  reading: S7Reading | null | undefined;
  problems: PlantProblem[];
  done: Done | null;
  scans: number;
}

export function rowOf(set: PlantSet, v: PlantSetValue, now: Now): RowState {
  if (!now.on) return "unknown";
  const place = `${set.id}: ${v.to}`;
  const told = (kind: PlantProblem["kind"]) => now.problems.some((p) => p.kind === kind && p.place === place);
  if (now.reading === null || told("missing")) return "missing";
  if (told("value")) return "value";
  if (told("twice")) return "twice";
  if (!now.reading) return "unknown";
  if (now.reading.forced) return "forced";
  const after = now.done?.id === set.id ? now.done.after.get(v.to) : undefined;
  if (after !== undefined) {
    if (after === now.reading.value) return "done";
    // The value on the screen may still be the one from before the click.
    return now.scans > now.done!.scans + 2 ? "gone" : "done";
  }
  if (told("driven")) return "driven";
  return equal(now.reading.value, v.value, now.reading.type) ? "same" : "changes";
}

export interface SafetyName {
  to: string;
  why: string;
  /** Only the name says so. */
  guess: boolean;
}

/** Which variables of a set are about safety, and how one knows. Nobody may take the rest for harmless. */
export function safetyOf(set: PlantSet, plan: PlantPlan | null, all: S7Signal[], confirmed: (name: string) => boolean): SafetyName[] {
  const given = new Set([...(plan?.initial ?? []), ...(plan?.links ?? [])].filter((x) => x.origin === "safety").map((x) => key(x.to)));
  return (set.values ?? []).flatMap((v): SafetyName[] => {
    const k = key(v.to);
    const signal = all.find((s) => [s.name, s.second, s.address].some((n) => n && key(n) === k));
    if (signal?.safety === "config") return [{ to: v.to, why: t("moduł fail-safe"), guess: false }];
    if (confirmed(v.to)) return [{ to: v.to, why: t("potwierdzony przez człowieka"), guess: false }];
    if (v.origin === "safety" || given.has(k)) return [{ to: v.to, why: t("zastępuje program Safety"), guess: false }];
    return signal?.safety ? [{ to: v.to, why: t("niepewne, wynika tylko z nazwy lub opisu"), guess: true }] : [];
  });
}

export const doubtful = (set: PlantSet): number => (set.values ?? []).filter(isAssumed).length;

/** Why the button does nothing now; empty: it works. */
export function closed(set: PlantSet | undefined, on: boolean, state: string | undefined): string {
  if (!set) return t("Tego zestawu nie ma w projekcie.");
  if (!set.values?.length) return t("Zestaw nie ma jeszcze żadnej zmiennej.");
  if (set.proposed) return t("To propozycja. Sprawdź wartości i zatwierdź zestaw.");
  if (!on) return t("Najpierw kliknij „Symuluj program”.");
  if (state !== "run" && state !== "pause") return t("Sterownik nie pracuje. Uruchom go, a potem ustaw zmienne.");
  return "";
}

const WHY = perLanguage((): Record<S7Refusal["why"], string> => ({ missing: t("nie ma jej w programie"), value: t("wartość nie pasuje do typu"), forced: t("jest wymuszona"), twice: t("jest wpisana dwa razy") }));
export const refusedText = (all: S7Refusal[]): string => t("Nic nie zapisano. {0}.", all.map((r) => `${r.to}: ${WHY()[r.why]}`).join("; "));

/** What comes from somebody else waits for the user, whatever it says about itself. */
export function asProposals(plan: PlantPlan): PlantPlan {
  return plan.sets?.length ? { ...plan, sets: plan.sets.map((s) => ({ ...s, proposed: true })) } : plan;
}

/** The plan with one set replaced, added or (null) taken away; an empty list leaves no trace. */
export function withSet(plan: PlantPlan | null, id: string, set: PlantSet | null): PlantPlan {
  const { sets: old = [], ...rest } = plan ?? { name: "Instalacja", spacing: 1 };
  const sets = set === null ? old.filter((s) => s.id !== id) : old.some((s) => s.id === id) ? old.map((s) => (s.id === id ? set : s)) : [...old, set];
  return sets.length ? { ...rest, sets } : rest;
}

/** What is wrong with a set that somebody types; empty: nothing. */
export function setWrong(set: PlantSet): string {
  const names = (set.values ?? []).map((v) => key(v.to));
  if (names.some((n) => !n)) return t("Zmienna nie ma nazwy.");
  const twice = names.findIndex((n, i) => names.indexOf(n) !== i);
  if (twice >= 0) return t("Zmienna {0} jest już w zestawie.", set.values![twice]!.to);
  return names.length > MOST_VALUES ? t("Zestaw ma najwyżej {0} zmiennych.", MOST_VALUES) : "";
}
