/** What the page of the signals makes of the description of a plant, without side effects. */
import type { PlantPlan, PlantReady } from "./plant";
import { t } from "../../shared/i18n/index.svelte";
import type { S7Said, S7Writer } from "../../shared/types/s7";

/** Entries by their group, in the order in which the groups come first. */
export function grouped<T extends { group?: string }>(list: T[]): { group: string; all: { one: T; at: number }[] }[] {
  const out: { group: string; all: { one: T; at: number }[] }[] = [];
  list.forEach((one, at) => {
    const group = one.group?.trim() ?? "";
    let there = out.find((g) => g.group === group);
    if (!there) out.push((there = { group, all: [] }));
    there.all.push({ one, at });
  });
  return out;
}

const TRUE = /^(true|1|bool#1|bool#true)$/i;
const FALSE = /^(false|0|bool#0|bool#false)$/i;

/** Whether two texts are the same value: `1` and `TRUE` of a bit, `5` and `5.0` of a number. */
export function same(a: string, b: string): boolean {
  const [x, y] = [a.trim(), b.trim()];
  if (x === y || (TRUE.test(x) && TRUE.test(y)) || (FALSE.test(x) && FALSE.test(y))) return true;
  const [n, m] = [Number(x), Number(y)];
  return !!x && !!y && Number.isFinite(n) && Number.isFinite(m) && n === m;
}

export type Standing = "yes" | "no" | "later" | "unknown";

/** How a condition for the start stands; `since` are milliseconds after it, null without one. */
export function standing(ready: PlantReady, said: S7Said | undefined, since: number | null): Standing {
  if (!said || said.error) return "unknown";
  if (said.holds) return "yes";
  // What comes with the start is not missing before it.
  if (ready.withinMs && (since === null || since < ready.withinMs)) return "later";
  return "no";
}

export interface Assumed {
  all: number;
  safety: number;
}

/** What stands in for a safety signal is assumed, whether somebody has said so or not. */
export const isAssumed = (x: { assumed?: boolean; origin?: string }): boolean => !!x.assumed || x.origin === "safety";

/** So much was not proven by the program; about safety it has to be said by name. */
export function assumptions(plan: PlantPlan | null): Assumed {
  const list = [...(plan?.initial ?? []), ...(plan?.links ?? [])].filter(isAssumed);
  return { all: list.length, safety: list.filter((x) => x.origin === "safety").length };
}

/** One entry of a list replaced, taken away (null), or added when it is not there yet. */
export function put<T>(list: T[] | undefined, at: number, one: T | null): T[] {
  const all = list ?? [];
  if (one === null) return all.filter((_, i) => i !== at);
  return at < all.length ? all.map((old, i) => (i === at ? one : old)) : [...all, one];
}

/** What has to hold so that a place gives the variable the wanted value; empty: that cannot be told. */
export function question(w: S7Writer, wanted: string): string {
  if (!w.condition || !["TRUE", "FALSE"].includes(wanted) || !["assign", "set", "reset"].includes(w.how)) return "";
  return (wanted === "TRUE") === (w.how !== "reset") ? w.condition : `NOT (${w.condition})`;
}

/** What in the description of the plant gives a variable its value. */
export function described(plan: PlantPlan | null, name: string): string[] {
  const it = (x: { to?: string }) => x.to?.toLowerCase() === name.toLowerCase();
  const out: string[] = [];
  const add = (found: boolean, text: string) => found && out.push(text);
  add(!!plan?.initial?.some(it), t("wartość początkowa z listy „Muszą być od początku”"));
  add(!!plan?.links?.some(it), t("powiązanie z opisu instalacji"));
  add(!!plan?.pulses?.some(it), t("impulsator napędu"));
  add(!!plan?.tracks?.some((track) => track.sensors?.some(it)), t("czujnik na torze"));
  add(!!plan?.start?.some(it), t("przycisk z listy „Rozruch”"));
  add(!!plan?.controls?.some(it), t("sygnał z „Obsługi”"));
  for (const s of plan?.sets ?? []) add(!!s.values?.some(it), t("zestaw „{0}”, gdy ktoś go użyje", s.name || s.id));
  return out;
}
