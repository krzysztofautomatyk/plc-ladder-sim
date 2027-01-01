import { describe, expect, it } from "vitest";
import type { S7Recording } from "../../shared/types/s7";
import { csvOf, FRESH, levelOf, lineOf, orderOf, planWrong, readPlan } from "./recording";

const made: S7Recording = { phase: "done", names: ["a;b", "c"], taken: 3, triggerMs: 20, samples: [[10, [0, null]], [20, [1, 5]], [30, [1, 7]]] };

describe("a recording", () => {
  it("has settings that survive a strange file", () => {
    expect(["", "{", "5"].map(readPlan)).toEqual([FRESH, FRESH, FRESH]);
    expect(readPlan('{"names":["a",1],"every":0,"before":-5,"after":1e9,"trigger":{"rising":false}}')).toEqual({ names: ["a"], every: 1, before: 0, after: 10000, trigger: { name: "", rising: false, level: "1" } });
  });
  it("takes nothing before the start when nothing triggers it", () => {
    expect(orderOf({ ...FRESH, names: ["a", "a ", ""] })).toMatchObject({ names: ["a"], trigger: null, before: 0, after: 400 });
    expect(orderOf({ ...FRESH, names: ["a"], trigger: { name: "t", rising: true, level: "1,5" } })).toMatchObject({ trigger: { name: "t", rising: true, level: 1.5 }, before: 100 });
  });
  it("knows what cannot be recorded", () => {
    expect(["TRUE", "false", "-2,5", "", "x"].map(levelOf)).toEqual([1, 0, -2.5, null, null]);
    const plan = { ...FRESH, names: ["a"] };
    expect(planWrong(plan)).toBe("");
    for (const bad of [FRESH, { ...plan, trigger: { name: "t", rising: true, level: "x" } }, { ...plan, before: 9000, after: 9000 }]) expect(planWrong(bad)).not.toBe("");
  });
  it("is drawn in steps and begins where there is a value", () => {
    expect(lineOf(made, 0, 100, 28)).toEqual({ path: "M0.0 24.0H50.0V4.0H100.0", low: 0, high: 1 });
    expect(lineOf(made, 1, 100, 28).path).toBe("M50.0 24.0H100.0V4.0");
  });
  it("goes into a file with times from the trigger", () => {
    expect(csvOf(made)).toBe('ms;"a;b";c\n-10;0;\n0;1;5\n10;1;7');
  });
});
