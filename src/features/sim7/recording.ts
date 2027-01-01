/** What a recording of the simulated CPU is told, and how it is drawn. No side effects. */
import { t } from "../../shared/i18n/index.svelte";
import type { S7Order, S7Recording } from "../../shared/types/s7";

export const RECORD = "s7:record";
/** As `src-tauri/src/s7/sim/recorder.rs` has them. */
export const MOST_NAMES = 16;
const MOST_SAMPLES = 10_000;

export interface Plan {
  names: string[];
  trigger: { name: string; rising: boolean; level: string };
  every: number;
  before: number;
  after: number;
}
export const FRESH: Plan = { names: [], trigger: { name: "", rising: true, level: "1" }, every: 1, before: 100, after: 400 };

const count = (value: unknown, or: number, least: number) => (typeof value === "number" && Number.isFinite(value) ? Math.min(MOST_SAMPLES, Math.max(least, Math.round(value))) : or);

/** What does not fit is left out: the file may come from another version. */
export function readPlan(text: string): Plan {
  try {
    const found = JSON.parse(text || "null") as Partial<Plan> | null;
    const trigger = found?.trigger;
    return {
      names: Array.isArray(found?.names) ? found.names.filter((n) => typeof n === "string").slice(0, MOST_NAMES) : [],
      trigger: {
        name: typeof trigger?.name === "string" ? trigger.name : "",
        rising: trigger?.rising !== false,
        level: typeof trigger?.level === "string" ? trigger.level : "1",
      },
      every: count(found?.every, FRESH.every, 1),
      before: count(found?.before, FRESH.before, 0),
      after: count(found?.after, FRESH.after, 1),
    };
  } catch {
    return FRESH;
  }
}

/** `TRUE` and `1,5` are levels as well; null is none. */
export function levelOf(text: string): number | null {
  const plain = text.trim().toUpperCase();
  if (plain === "TRUE") return 1;
  if (plain === "FALSE") return 0;
  const n = plain ? Number(plain.replace(",", ".")) : NaN;
  return Number.isFinite(n) ? n : null;
}

/** Why it cannot begin; empty: it can. */
export function planWrong(plan: Plan): string {
  if (!plan.names.some((n) => n.trim())) return t("Dodaj zmienną do nagrania.");
  if (plan.trigger.name.trim() && levelOf(plan.trigger.level) === null) return t("Próg wyzwalacza nie jest liczbą.");
  if (plan.before + plan.after > MOST_SAMPLES) return t("Nagranie może mieć najwyżej {0} próbek.", MOST_SAMPLES);
  return "";
}

export function orderOf(plan: Plan): S7Order {
  const name = plan.trigger.name.trim();
  return {
    names: [...new Set(plan.names.map((n) => n.trim()).filter(Boolean))],
    trigger: name ? { name, rising: plan.trigger.rising, level: levelOf(plan.trigger.level) ?? 1 } : null,
    every: plan.every,
    before: name ? plan.before : 0,
    after: plan.after,
  };
}

/** The line of one variable, in steps: a value holds until the next sample. */
export function lineOf(recording: S7Recording, row: number, width: number, height: number): { path: string; low: number; high: number } {
  const { samples } = recording;
  const values = samples.map(([, all]) => all[row] ?? null);
  const real = values.filter((v) => v !== null);
  const low = real.reduce((a, b) => Math.min(a, b), Infinity);
  const high = real.reduce((a, b) => Math.max(a, b), -Infinity);
  if (!real.length) return { path: "", low: 0, high: 0 };
  const [from, to] = [samples[0]![0], samples.at(-1)![0]];
  const x = (ms: number) => (((ms - from) / Math.max(1, to - from)) * width).toFixed(1);
  const y = (v: number) => (high === low ? height / 2 : height - 4 - ((v - low) / (high - low)) * (height - 8)).toFixed(1);
  let path = "";
  let last: number | null = null;
  values.forEach((v, i) => {
    const at = x(samples[i]![0]);
    if (v === null) {
      if (last !== null) path += `H${at}`;
    } else if (last === null) path += `M${at} ${y(v)}`;
    else if (v !== last) path += `H${at}V${y(v)}`;
    else if (i === values.length - 1) path += `H${at}`;
    last = v;
  });
  return { path, low, high };
}

/** For a spreadsheet: times are counted from the trigger. */
export function csvOf(recording: S7Recording): string {
  const zero = recording.triggerMs ?? recording.samples[0]?.[0] ?? 0;
  const cell = (text: string) => (/[";\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text);
  return [["ms", ...recording.names].map(cell).join(";"), ...recording.samples.map(([ms, values]) => [ms - zero, ...values.map((v) => v ?? "")].join(";"))].join("\n");
}
