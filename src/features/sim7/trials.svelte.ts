/** The test scenarios of the open project, and what they gave when they were run last. */
import { localeTag, t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { savedFile } from "../../shared/stores/savedFile.svelte";
import { keepMeta, readMeta } from "../../shared/stores/mainMeta";
import { plc } from "../../shared/stores/plc.svelte";
import type { S7Outcome } from "../../shared/types/s7";
import { mirror } from "../mirror/mirror.svelte";
import { s7 } from "./s7.svelte";
import { freshStep, readTrials, reportOf, stepsOf, TRIALS, trialWrong, watchOf, type Trial } from "./trials";

interface Result {
  outcome: S7Outcome;
  /** What was tested: the program, the plant and the scenario itself. */
  of: string;
}

const FAILED: S7Outcome = { passed: false, line_runs: null, error: null, steps: [], changes: [], events: [] };

class Trials {
  readonly all = $derived(readTrials(readMeta(TRIALS)));
  /** The one on the screen. */
  open = $state("");
  readonly current = $derived(this.all.find((x) => x.id === this.open) ?? this.all[0] ?? null);
  busy = $state("");
  private stop = false;
  private results = $state.raw<Record<string, Result>>({});

  private keep = (all: Trial[]) => keepMeta(TRIALS, all.length ? JSON.stringify(all) : "");

  add() {
    const names = new Set(this.all.map((x) => x.name));
    let n = this.all.length + 1;
    while (names.has(t("Scenariusz {0}", n))) n++;
    const trial: Trial = { id: `trial_${crypto.randomUUID().slice(0, 8)}`, name: t("Scenariusz {0}", n), steps: [freshStep()] };
    this.keep([...this.all, trial]);
    this.open = trial.id;
  }
  copy(trial: Trial) {
    const twin = { ...structuredClone($state.snapshot(trial)), id: `trial_${crypto.randomUUID().slice(0, 8)}`, name: t("{0} (kopia)", trial.name) };
    this.keep([...this.all, twin]);
    this.open = twin.id;
  }
  put = (trial: Trial) => this.keep(this.all.map((x) => (x.id === trial.id ? trial : x)));
  drop = (id: string) => this.keep(this.all.filter((x) => x.id !== id));

  private subject = (trial: Trial) => `${plc.activeProjectId}|${mirror.id}|${mirror.cpuName}|${JSON.stringify(s7.plan)}|${JSON.stringify(stepsOf(trial))}`;
  /** The last result; `old` when the program or the scenario has changed since. */
  resultOf(trial: Trial): { outcome: S7Outcome; old: boolean } | null {
    const found = this.results[trial.id];
    return found ? { outcome: found.outcome, old: found.of !== this.subject(trial) } : null;
  }

  private async one(trial: Trial) {
    this.busy = trial.id;
    const of = this.subject(trial);
    const res = await api.s7Trial(mirror.id, mirror.cpu, s7.plan, { name: trial.name, steps: stepsOf(trial), watch: watchOf(trial) });
    this.results = { ...this.results, [trial.id]: { of, outcome: res.ok && res.data ? res.data : { ...FAILED, error: res.error ?? t("Nieznany błąd") } } };
  }

  /** One after the other: each of them needs a processor of its own. */
  async run(list: Trial[]) {
    if (this.busy) return;
    this.stop = false;
    try {
      for (const trial of list) {
        if (this.stop) return;
        if (!trialWrong(trial)) await this.one(trial);
      }
    } finally {
      this.busy = "";
    }
  }
  /** After the scenario that is running now. */
  cancel = () => (this.stop = true);

  async report() {
    const done = this.all.flatMap((trial) => {
      const found = this.resultOf(trial);
      return found && !found.old ? [{ trial, outcome: found.outcome }] : [];
    });
    const name = `${plc.projectName} ${t("testy")}.md`;
    const res = await api.saveTextFile(name, reportOf(plc.projectName, new Date().toLocaleString(localeTag()), done));
    if (res.ok && res.data) savedFile.show(res.data, t("Raport zapisany"));
    else savedFile.fail(name, res.error ?? "");
  }
}

export const trials = new Trials();
