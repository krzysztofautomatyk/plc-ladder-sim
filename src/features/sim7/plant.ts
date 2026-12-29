/** The description of a plant: its file, its problems and the words for them. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { Origin, PlantPlan, DriveState, PlantProblem } from "../../shared/types/plant";

export type * from "../../shared/types/plant";

export const DRIVE_STATES = perLanguage((): Record<DriveState, string> => ({
  inhibited: t("blokada załączenia"),
  readyToSwitchOn: t("gotowy do załączenia"),
  switchedOn: t("załączony"),
  running: t("pracuje"),
  stopping: t("zatrzymuje się"),
  fault: t("usterka"),
  dead: t("bez zasilania"),
}));

/** Reads a description of a plant; says in words what is wrong with it. */
export function parsePlan(text: string): { plan: PlantPlan } | { error: string } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    return { error: t("To nie jest poprawny plik JSON: {0}", e instanceof Error ? e.message : String(e)) };
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return { error: t("Opis instalacji musi być obiektem.") };
  const plan = raw as Partial<PlantPlan>;
  for (const key of ["initial", "start", "links", "drives", "pulses", "tracks", "carriers", "controls", "ready", "sets"] as const) {
    const list: unknown = plan[key];
    if (list === undefined) continue;
    if (!Array.isArray(list)) return { error: t("„{0}” musi być listą.", key) };
    if (list.some((one) => typeof one !== "object" || one === null || Array.isArray(one))) return { error: t("W „{0}” każdy wpis musi być obiektem.", key) };
  }
  const names = (plan.tracks ?? []).map((t) => t.name);
  const twice = names.find((n, i) => names.indexOf(n) !== i);
  if (twice) return { error: t("Dwa tory mają nazwę „{0}”.", twice) };
  for (const s of plan.sets ?? []) {
    const { id, values = [] } = s;
    if (typeof id !== "string" || !id || !Array.isArray(values) || values.some((v) => typeof v !== "object" || v === null || typeof v.to !== "string" || typeof v.value !== "string")) {
      return { error: t("Zestaw zmiennych musi mieć id oraz listę „values” z „to” i „value”.") };
    }
  }
  return { plan: { ...plan, name: plan.name ?? "Instalacja", spacing: plan.spacing ?? 1 } };
}

const PROBLEMS = perLanguage((): Record<PlantProblem["kind"], string> => ({
  missing: t("nie ma tego w projekcie"),
  value: t("zła wartość"),
  driven: t("tę zmienną ustawia już powiązanie"),
  twice: t("wpisane dwa razy"),
  word: t("nieznane słowo"),
}));
export const problemText = (p: PlantProblem) => PROBLEMS()[p.kind] ?? t("nie pasuje");

export const ORIGINS = perLanguage((): Record<Origin, string> => ({
  "": "—",
  contact: "styk",
  plc: t("inny sterownik"),
  hmi: t("panel HMI"),
  safety: t("program Safety"),
  device: t("urządzenie"),
  parameter: "parametr",
}));

export const count = (plan: PlantPlan) =>
  t("{0} napędów, {1} torów, {2} wózków, {3} powiązań", plan.drives?.length ?? 0, plan.tracks?.length ?? 0, plan.carriers?.length ?? 0, plan.links?.length ?? 0);
