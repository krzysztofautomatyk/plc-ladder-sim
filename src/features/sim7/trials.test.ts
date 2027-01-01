import { describe, expect, it } from "vitest";
import type { S7Outcome } from "../../shared/types/s7";
import { freshStep, readTrials, reportOf, stepsOf, trialError, trialWrong, watchOf, type Trial, type TrialStep } from "./trials";

const step = (more: Partial<TrialStep> = {}): TrialStep => ({ ...freshStep(), ...more });
const trial = (...steps: TrialStep[]): Trial => ({ id: "x", name: "Start", steps });
const checks = step({ set: [["#", "1"]], expect: [['"Q"', "TRUE"]] });

describe("test scenarios", () => {
  it("are read from the project, without what is not one", () => {
    const good = trial(checks);
    expect(readTrials(JSON.stringify([good]))).toEqual([good]);
    expect(readTrials(JSON.stringify([null, { id: 1 }, { id: "a", name: "b", steps: [null, { runMs: "x", set: [["a"], ["a", "b"]] }] }]))).toEqual([{ id: "a", name: "b", steps: [freshStep(), step({ set: [["a", "b"]] })] }]);
    expect(["", "{", "5", "null"].map(readTrials)).toEqual([[], [], [], []]);
  });
  it("go to the simulator without unfinished lines", () => {
    const one = step({ set: [[" a ", " 5 "], ["", "7"]], force: [["f", "TRUE"], ["g", " "]], expect: [["a", "5"]] });
    expect(stepsOf(trial(one))).toEqual([{ launch: false, runMs: 1000, set: { a: "5" }, force: { f: "TRUE", g: null }, expect: { a: "5" } }]);
    expect(watchOf(trial(one, one))).toEqual(["a"]);
  });
  it("say why they cannot be run", () => {
    expect(trialWrong(trial(checks))).toBe("");
    const bad = [trial(), trial(step()), trial(checks, step({ set: [["a", ""]] })), trial(checks, step({ expect: [["a", "1"], ["A", "2"]] })), trial({ ...checks, runMs: 3_600_001 })];
    for (const one of bad) expect(trialWrong(one)).not.toBe("");
  });
  it("say an error of the simulator in words", () => {
    expect(trialError("steps[1]: S7_NO_VARIABLE: \"D\".x")).toBe('Krok 2: Program nie ma zmiennej "D".x.');
    expect(trialError("SOMETHING: else")).toBe("SOMETHING: else");
  });
  it("give a report with what was expected and what came", () => {
    const outcome: S7Outcome = {
      passed: false, line_runs: null, error: null, changes: [], events: [],
      steps: [{ step: 0, atMs: 1000, passed: false, failed: [{ name: '"Q"', expected: "TRUE", actual: "FALSE" }], watch: {}, notReady: [] }],
    };
    const text = reportOf("Linia", "dziś", [{ trial: trial({ ...checks, title: "a|b" }, checks), outcome }]);
    expect(text).toContain("## NIE: Start");
    expect(text).toContain('"Q" jest FALSE, a miało być TRUE');
    expect(text).toContain("a\\|b");
    expect(text).toContain("nie wykonano");
    expect(text).toContain("Udane scenariusze: 0 z 1.");
  });
});
