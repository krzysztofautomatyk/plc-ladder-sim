/** Test scenarios of an S7 program as they stand in the project. No side effects. */
import { t } from "../../shared/i18n/index.svelte";
import type { S7Outcome, S7TrialStep } from "../../shared/types/s7";
import { eventText } from "./words";

export const TRIALS = "s7:trials";
/** As `src-tauri/src/s7/trial.rs` has them. */
export const MOST_STEPS = 100;
export const MOST_MS = 3_600_000;

/** A variable and what is typed for it; an empty value of a force lets it go. */
export type Pair = [name: string, value: string];
export interface TrialStep {
  title: string;
  launch: boolean;
  set: Pair[];
  force: Pair[];
  runMs: number;
  expect: Pair[];
}
export interface Trial {
  id: string;
  name: string;
  steps: TrialStep[];
}

export const freshStep = (): TrialStep => ({ title: "", launch: false, set: [], force: [], runMs: 1000, expect: [] });

const pairs = (list: unknown): Pair[] => (Array.isArray(list) ? list.filter((p): p is Pair => Array.isArray(p) && p.length === 2 && p.every((x) => typeof x === "string")) : []);

/** What is not a scenario is left out: the file may come from another version or from GitHub. */
export function readTrials(text: string): Trial[] {
  try {
    const all: unknown = JSON.parse(text || "[]");
    if (!Array.isArray(all)) return [];
    return (all as Array<Partial<Trial> | null>).flatMap((one) => {
      if (typeof one?.id !== "string" || typeof one.name !== "string" || !Array.isArray(one.steps)) return [];
      const steps = (one.steps as Array<Partial<TrialStep> | null>).map((s) => ({
        title: typeof s?.title === "string" ? s.title : "",
        launch: s?.launch === true,
        set: pairs(s?.set),
        force: pairs(s?.force),
        runMs: Number.isFinite(s?.runMs) ? Math.max(1, Math.round(s!.runMs!)) : 1000,
        expect: pairs(s?.expect),
      }));
      return [{ id: one.id, name: one.name, steps }];
    });
  } catch {
    return [];
  }
}

const filled = (list: Pair[]) => list.filter(([name]) => name.trim());
const named = (list: Pair[]) => Object.fromEntries(filled(list).map(([name, value]) => [name.trim(), value.trim()]));

/** As the simulator takes them; a line without a variable is not finished and does not count. */
export const stepsOf = (trial: Trial): S7TrialStep[] =>
  trial.steps.map((s) => ({
    launch: s.launch,
    set: named(s.set),
    force: Object.fromEntries(Object.entries(named(s.force)).map(([name, value]) => [name, value || null])),
    runMs: s.runMs,
    expect: named(s.expect),
  }));

/** What the scenario looks at, for the table of the result. */
export const watchOf = (trial: Trial): string[] => [...new Set(trial.steps.flatMap((s) => filled(s.expect).map(([name]) => name.trim())))].slice(0, 100);

/** Why it cannot be run; empty: it can. */
export function trialWrong(trial: Trial): string {
  if (!trial.steps.length) return t("Scenariusz nie ma kroków.");
  if (!trial.steps.some((s) => filled(s.expect).length)) return t("Scenariusz niczego nie sprawdza. Dodaj oczekiwaną wartość.");
  if (trial.steps.reduce((sum, s) => sum + s.runMs, 0) > MOST_MS) return t("Scenariusz może trwać najwyżej godzinę czasu sterownika.");
  for (const [i, s] of trial.steps.entries()) {
    const empty = [...s.set, ...s.expect].find(([name, value]) => name.trim() && !value.trim());
    if (empty) return t("Krok {0}: zmienna {1} nie ma wartości.", i + 1, empty[0]);
    for (const list of [s.set, s.force, s.expect]) {
      const names = filled(list).map(([name]) => name.trim().toLowerCase());
      const twice = names.find((name, at) => names.indexOf(name) !== at);
      if (twice) return t("Krok {0}: zmienna {1} jest wpisana dwa razy.", i + 1, twice);
    }
  }
  return "";
}

export function trialError(error: string): string {
  const step = /^steps\[(\d+)\]: (.*)$/s.exec(error);
  const [code = "", ...rest] = (step?.[2] ?? error).split(": ");
  const more = rest.join(": ");
  const said: Record<string, string> = {
    S7_NO_VARIABLE: t("Program nie ma zmiennej {0}.", more),
    S7_BAD_VALUE: t("Wartość nie pasuje do typu zmiennej: {0}.", more),
    S7_NO_PLACE: t("Projekt nie ma opisu instalacji, więc nie ma przycisków rozruchu do naciśnięcia."),
    S7_NOT_LOADED: t("Najpierw wczytaj program do symulatora."),
    TEST_TIME: t("Test trwał dłużej niż minutę i został przerwany. Skróć czasy albo podziel scenariusz."),
    CPU_STOPPED: t("Błąd programu zatrzymał sterownik."),
  };
  return (step ? `${t("Krok {0}", Number(step[1]) + 1)}: ` : "") + (said[code] ?? error);
}

const cell = (text: string) => text.replaceAll("|", "\\|").replaceAll("\n", " ");
const mark = (passed: boolean) => (passed ? t("OK") : t("NIE"));

/** A report as Markdown, which can also be read as it is. */
export function reportOf(project: string, at: string, all: { trial: Trial; outcome: S7Outcome }[]): string {
  const good = all.filter((a) => a.outcome.passed).length;
  const lines = [`# ${t("Raport z testów: {0}", project)}`, "", at, "", t("Udane scenariusze: {0} z {1}.", good, all.length), "", t("Testy wykonał symulator, a nie sterownik. Nie zastępują prób na obiekcie ani odbioru Safety."), ""];
  for (const { trial, outcome } of all) {
    lines.push(`## ${mark(outcome.passed)}: ${trial.name}`, "");
    if (outcome.error) lines.push(trialError(outcome.error), "");
    lines.push(`| ${t("Krok")} | ${t("Czas")} | ${t("Ustawiono")} | ${t("Oczekiwano")} | ${t("Wynik")} |`, "|---|---|---|---|---|");
    trial.steps.forEach((s, i) => {
      const done = outcome.steps[i];
      const failed = done?.failed.map((f) => t("{0} jest {1}, a miało być {2}", f.name, f.actual, f.expected)).join("; ");
      const set = [...(s.launch ? [t("przyciski rozruchu")] : []), ...filled(s.set).map(([n, v]) => `${n} = ${v}`), ...filled(s.force).map(([n, v]) => (v ? t("wymuszono {0} = {1}", n, v) : t("zwolniono {0}", n)))];
      lines.push(`| ${[`${i + 1}. ${s.title}`.trim(), `${done ? done.atMs : "—"} ms`, set.join("; "), filled(s.expect).map(([n, v]) => `${n} = ${v}`).join("; "), !done ? t("nie wykonano") : failed || mark(true)].map(cell).join(" | ")} |`);
    });
    if (outcome.events.length) lines.push("", ...outcome.events.map((e) => `- ${eventText(e)}${e.block ? `, ${e.block}` : ""}`));
    lines.push("");
  }
  return lines.join("\n");
}
