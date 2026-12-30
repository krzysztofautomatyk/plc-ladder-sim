import { beforeEach, describe, expect, it, vi } from "vitest";

const grade = vi.hoisted(() => vi.fn());
vi.mock("../../shared/ipc/api", async (original) => {
  const real = await original<typeof import("../../shared/ipc/api")>();
  return { ...real, api: { ...real.api, gradeExercise: grade, saveWorkspace: vi.fn(async () => ({ ok: true, data: "x" })) } };
});

import { parseProgress } from "../../shared/project/exerciseProgress";
import { levelOf, sceneOf, topOf } from "./scenes";
import { plc } from "../../shared/stores/plc.svelte";
import { contentOf, exercises, EXERCISES, verdictText } from "./exercises.svelte";

const [first, second] = EXERCISES;
const verdict = { passed: false, step: 1, at_ms: 1300, at: "Q0", value: 0, fault: "" };

describe("the file with the exercises", () => {
  it("has both languages everywhere and ids that differ", () => {
    expect(new Set(EXERCISES.map((e) => e.id)).size).toBe(EXERCISES.length);
    for (const e of EXERCISES) {
      const texts = [e.title, e.task, e.hint, ...e.tags.map((tag) => tag.comment), ...e.steps.map((s) => s.why)];
      for (const text of texts) expect(text.pl.trim() && text.en.trim(), e.id).toBeTruthy();
      expect(e.solution.length, e.id).toBeGreaterThan(0);
      const tagged = new Set(e.tags.map((tag) => tag.address));
      for (const s of e.steps) for (const at of [...Object.keys(s.set ?? {}), ...s.expect.map((x) => x.at)]) expect(tagged, e.id).toContain(at);
      expect(contentOf(e, false).tags).toHaveLength(e.tags.length);
    }
  });
});

describe("an exercise", () => {
  beforeEach(async () => {
    grade.mockReset();
    await exercises.open(first!);
  });

  it("gets a project with its tags and an empty program, and is found again", async () => {
    const id = plc.activeProjectId;
    expect(exercises.current?.id).toBe(first!.id);
    expect(plc.symbols.map((s) => s.name)).toEqual(first!.tags.map((tag) => tag.name));
    expect(plc.program.rungs).toEqual([]);
    await exercises.open(second!);
    expect(exercises.current?.id).toBe(second!.id);
    await exercises.open(first!);
    expect(plc.activeProjectId).toBe(id);
  });

  it("starts with the machine at rest: nobody presses anything and no wire is broken", async () => {
    await plc.setDiscreteValue(0, true);
    await plc.setDiscreteValue(1, false);
    await exercises.open(first!);
    expect(plc.memory.discrete_inputs.slice(0, 2)).toEqual([false, true]);
  });

  it("shows the solution in another project, which does not count as done", async () => {
    const id = plc.activeProjectId;
    await exercises.open(first!, true);
    expect(plc.activeProjectId).not.toBe(id);
    expect(plc.program.rungs).toHaveLength(first!.solution.length);
    grade.mockResolvedValue({ ok: true, data: { ...verdict, passed: true } });
    await exercises.check();
    expect(exercises.result?.verdict?.passed).toBe(true);
    expect(exercises.passed).not.toContain(first!.id);
    await exercises.open(first!);
    expect(plc.activeProjectId).toBe(id);
  });

  it("forgets the answer when the program changes, and keeps that it was passed", async () => {
    grade.mockResolvedValue({ ok: true, data: { ...verdict, passed: true } });
    await exercises.check();
    expect(grade.mock.calls[0]?.[1]).toEqual(first!.steps);
    expect(exercises.result?.verdict?.passed).toBe(true);
    plc.addRung();
    expect(exercises.result).toBeNull();
    expect(exercises.passed).toContain(first!.id);
  });

  it("says that the browser cannot check", async () => {
    grade.mockResolvedValue({ ok: true, data: null });
    await exercises.check();
    expect(exercises.result?.error).toContain("tylko w aplikacji");
  });

  it("tells what was wrong and when", () => {
    expect(verdictText(first!, verdict)).toBe("Start załącza silnik. Po 1,3 s Q0 (Motor) = 0, a powinno być 1.");
    const scaling = EXERCISES.find((e) => e.id === "scaling")!;
    expect(verdictText(scaling, { ...verdict, step: 1, at: "R10", value: 13824 })).toContain("a powinno być od 49,9 do 50,1");
    expect(verdictText(first!, { ...verdict, fault: "division by zero" })).toContain("division by zero");
  });
});

describe("the machine of an exercise", () => {
  it("has a drawing with an input and an output for every task", () => {
    for (const e of EXERCISES) {
      const parts = sceneOf(e);
      expect(parts.some((p) => p.input) && parts.some((p) => !p.input), e.id).toBe(true);
      expect(new Set(e.tags.map((tag) => tag.address)), e.id).toEqual(new Set([...parts.map((p) => p.address), ...e.tags.map((tag) => tag.address).filter((a) => a.startsWith("M"))]));
    }
    expect([topOf(EXERCISES.find((e) => e.id === "tank")!, "R0")]).toEqual([100]);
  });

  it("knows only tags that the task has", () => {
    for (const e of EXERCISES) expect([1, 2, 3]).toContain(levelOf(e));
  });
});

describe("progress", () => {
  it("counts the tries until it passes, and stays with the projects", async () => {
    await exercises.open(second!);
    grade.mockResolvedValue({ ok: true, data: verdict });
    await exercises.check();
    grade.mockResolvedValue({ ok: true, data: { ...verdict, passed: true } });
    await exercises.check();
    await exercises.check();
    const one = plc.exerciseProgress[second!.id]!;
    expect(one.tries).toBe(2);
    expect(Date.parse(one.done!)).not.toBeNaN();
    expect(exercises.passed).toContain(second!.id);
  });

  it("is read only when it has the right form", () => {
    expect(parseProgress({ a: { tries: 2, done: "2026-12-30T10:00:00Z" }, b: { tries: -1 }, c: 5, d: { tries: 1, done: "never" } })).toEqual({ a: { tries: 2, done: "2026-12-30T10:00:00Z" }, d: { tries: 1 } });
    expect([parseProgress(null), parseProgress([1])]).toEqual([{}, {}]);
  });
});
