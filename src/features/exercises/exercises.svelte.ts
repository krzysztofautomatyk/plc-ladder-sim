/**
 * Exercises for the ordinary editor: a task, a project to solve it in and a check.
 *
 * `exercises.json` holds the tasks. The check itself is in Rust (`src-tauri/src/plc/exercise.rs`): the program runs
 * on a process image of its own while the steps of the exercise move the inputs. The tests there run every solution.
 */
import { language, localeTag, t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { downloadText } from "../../shared/lib/downloadText";
import { parseVarString } from "../../shared/ladder/address/addressFormat";
import { createMainProgram, createUserProgram, flattenProjectPrograms, MAIN_PROGRAM_ID, programsContent } from "../../shared/project/projectPrograms";
import { createWatchTable } from "../../shared/project/watchTables";
import { plc } from "../../shared/stores/plc.svelte";
import type { ExerciseStep, ExerciseVerdict, PlcProgramUnit, PlcSymbol, ProjectFile, Rung, TiaProject } from "../../shared/types";
import list from "./exercises.json";
import { levelOf } from "./scenes";

export interface Bilingual {
  pl: string;
  en: string;
}

export interface Exercise {
  id: string;
  title: Bilingual;
  task: Bilingual;
  hint: Bilingual;
  /** `rest`: the input is on while nobody touches the machine, as with a normally closed button. */
  tags: { address: string; name: string; comment: Bilingual; rest?: 1 }[];
  steps: (ExerciseStep & { why: Bilingual })[];
  solution: Rung[];
}

export const EXERCISES = list as unknown as Exercise[];

/** Metadata of the main program: the exercise of the project, and whether the project is its solution. */
const EXERCISE = "exercise:id";
const SOLUTION = "exercise:solution";
const STORE = "plc-sim-exercises";

export const said = (text: Bilingual) => (language.current === "en" ? text.en : text.pl);

const noteOf = (programs: PlcProgramUnit[] | undefined, key: string) =>
  programs?.find((p) => p.kind === "main")?.program.metadata?.[key] ?? "";

/** What a new project for the exercise begins with. */
export function contentOf(exercise: Exercise, solved: boolean): TiaProject {
  const tags = exercise.tags.map((tag, i): PlcSymbol => {
    const { address, display } = parseVarString(tag.address, "plc_sim")!;
    return {
      id: `exercise_tag_${i}`,
      name: tag.name,
      area: address.area,
      index: address.index,
      data_type: address.area === "holding" ? "word" : "bool",
      comment: said(tag.comment),
      address_display: display,
    };
  });
  const unit = createUserProgram("Program_1", solved ? structuredClone(exercise.solution) : [], { description: said(exercise.task) });
  const main = createMainProgram([unit.id]);
  main.program.metadata = { [EXERCISE]: exercise.id, ...(solved ? { [SOLUTION]: "1" } : {}) };
  return { name: said(exercise.title), programs: [main, unit], tags, seeds: [] };
}

/** Why the program does not pass, in words. */
export function verdictText(exercise: Exercise, verdict: ExerciseVerdict): string {
  const step = exercise.steps[verdict.step];
  const after = (verdict.at_ms / 1000).toLocaleString(localeTag(), { maximumFractionDigits: 2 });
  if (verdict.fault) return t("Po {0} s program zatrzymał się z błędem: {1}", after, verdict.fault);
  const wanted = step?.expect.find((e) => e.at === verdict.at);
  if (!step || !wanted) return t("Program nie przeszedł kroku {0}.", verdict.step + 1);
  const number = (value: number) => value.toLocaleString(localeTag(), { maximumFractionDigits: 3 });
  const right = wanted.from === wanted.to ? number(wanted.to) : t("od {0} do {1}", number(wanted.from), number(wanted.to));
  const name = exercise.tags.find((tag) => tag.address === verdict.at)?.name;
  return t("{0} Po {1} s {2} = {3}, a powinno być {4}.", said(step.why), after, name ? `${verdict.at} (${name})` : verdict.at, number(verdict.value), right);
}

/** Before 1.17 the ticks stood in the storage of the window. */
function oldPassed(): string[] {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(STORE) ?? "[]");
    return Array.isArray(found) ? found.filter((id): id is string => typeof id === "string") : [];
  } catch {
    return [];
  }
}

const csv = (cells: (string | number)[]) => cells.map((c) => `"${String(c).replaceAll('"', '""')}"`).join(";");

class Exercises {
  private readonly old = oldPassed();
  readonly passed = $derived([...new Set([...this.old, ...Object.entries(plc.exerciseProgress).flatMap(([id, one]) => (one.done ? [id] : []))])]);
  busy = $state(false);
  private answer = $state.raw<{ of: string; programs: string; verdict: ExerciseVerdict | null; error: string } | null>(null);

  /** The exercise that the open project belongs to. */
  readonly current = $derived.by(() => {
    const id = plc.activeProjectId === null ? "" : noteOf(plc.programs, EXERCISE);
    return EXERCISES.find((e) => e.id === id) ?? null;
  });
  /** The open project shows the solution. */
  readonly solved = $derived(noteOf(plc.programs, SOLUTION) !== "");
  /** The last answer, as long as the program is the one that was checked. */
  readonly result = $derived(
    this.answer && this.answer.of === plc.activeProjectId && this.answer.programs === programsContent(plc.programs) ? this.answer : null,
  );
  readonly next = $derived(this.current ? (EXERCISES[EXERCISES.indexOf(this.current) + 1] ?? null) : null);

  private projectOf(exercise: Exercise, solved: boolean): ProjectFile | undefined {
    return plc.projects.find((p) => noteOf(p.programs, EXERCISE) === exercise.id && !!noteOf(p.programs, SOLUTION) === solved);
  }

  begun = (exercise: Exercise) => !!this.projectOf(exercise, false);

  /** Opens the project of the exercise, a new one the first time. */
  async open(exercise: Exercise, solved = false) {
    const found = this.projectOf(exercise, solved)?.id;
    if (found) {
      await plc.openProject(found);
    } else {
      const title = said(exercise.title);
      const watch = createWatchTable(title, 2, [
        {
          id: "exercise_ws",
          name: title,
          items: exercise.tags.map((tag, i) => ({
            id: `exercise_wi_${i}`,
            address: tag.address,
            tagId: `exercise_tag_${i}`,
            access: tag.address.startsWith("Q") ? ("ro" as const) : ("rw" as const),
          })),
        },
      ]);
      await plc.newProject(solved ? t("{0} — rozwiązanie", title) : title, "plc_sim", contentOf(exercise, solved), watch, "work");
    }
    // The machine at rest: otherwise a right solution would not start before the user finds out why.
    for (const { address, rest } of exercise.tags) {
      if (address.startsWith("I")) await plc.setDiscreteValue(parseVarString(address, "plc_sim")!.address.index, rest === 1);
    }
    const unit = plc.programs.find((p) => p.kind === "program");
    if (unit && this.current === exercise) plc.selectProgram(unit.id);
  }

  async check() {
    const exercise = this.current;
    const of = plc.activeProjectId;
    if (!exercise || !of || this.busy) return;
    const units = $state.snapshot(plc.programs) as PlcProgramUnit[];
    const programs = programsContent(units);
    const flat = flattenProjectPrograms(units, plc.projectName, MAIN_PROGRAM_ID);
    if (!flat.program) {
      this.answer = { of, programs, verdict: null, error: flat.errors.join("; ") };
      return;
    }
    this.busy = true;
    const res = await api.gradeExercise(flat.program, exercise.steps);
    this.busy = false;
    const verdict = res.ok ? (res.data ?? null) : null;
    this.answer = { of, programs, verdict, error: verdict ? "" : (res.error ?? t("Sprawdzanie działa tylko w aplikacji na komputerze.")) };
    // A look at the solution is no try.
    if (!verdict || this.solved) return;
    const before = plc.exerciseProgress[exercise.id] ?? { tries: 0 };
    const done = before.done ?? (verdict.passed ? new Date().toISOString() : undefined);
    // After it has passed the number of tries tells how long it took.
    const tries = before.done ? before.tries : before.tries + 1;
    if (done !== before.done || tries !== before.tries) await plc.saveExercises({ ...plc.exerciseProgress, [exercise.id]: { tries, ...(done ? { done } : {}) } });
  }

  /** A table for the teacher: every exercise with its level, the tries and the date. The user gives the name. */
  async report(name: string) {
    const rows = EXERCISES.map((e) => {
      const one = plc.exerciseProgress[e.id];
      const done = one?.done ? new Date(one.done).toLocaleString(localeTag()) : "";
      return csv([name, said(e.title), levelOf(e), this.passed.includes(e.id) ? t("zrobione") : one ? t("w trakcie") : "", one?.tries ?? 0, done]);
    });
    const head = csv([t("Osoba"), t("Ćwiczenie"), t("Poziom"), t("Stan"), t("Próby"), t("Zaliczone")]);
    // The mark at the beginning tells Excel that this is UTF-8.
    await downloadText(`${t("postepy-cwiczenia")}.csv`, `\ufeff${[head, ...rows].join("\r\n")}\r\n`);
  }
}

export const exercises = new Exercises();
