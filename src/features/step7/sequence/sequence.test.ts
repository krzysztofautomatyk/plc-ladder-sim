/** Sequences: every change leaves steps and transitions one after the other, and the chart has a place for each. */
import { describe, expect, it } from "vitest";
import type { MirrorBody, MirrorSequence } from "../../../shared/types/mirror";
import { emptyBody } from "../model/edit";
import { conditionText, headOf, headText } from "./actions";
import { backOf, isStep, reached, waysOf, withWays } from "./chain";
import { layoutChart } from "./chart";
import { lintSequence } from "./lint";
import { edit, finish, insertOne, insertPair, lead, move, openBranch, paste, pick, remove, rename, renumber, setInit, shift, type Done } from "./ops";

const ok = (done: Done): MirrorBody => {
  if ("why" in done) throw new Error(done.why);
  return done.body;
};
const start = () => emptyBody("FB", "GRAPH");
const ways = (b: MirrorBody) => [...waysOf(b.sequence!)].map(([k, all]) => `${k}>${all.join(",")}`).join(" ");
/** S1 T1 S2 T2 S3 T3 and back to S1. */
const ring = () => ok(lead(ok(insertPair(ok(insertPair(start(), "T1")), "T2")), "T3", "S1"));

describe("changes of a sequence", () => {
  it("begins with a step and a transition and grows downwards", () => {
    expect(ways(start())).toBe("S1>T1 T1>");
    expect(ways(ring())).toBe("S1>T1 S2>T2 S3>T3 T1>S2 T2>S3 T3>S1");
    expect(ways(ok(insertPair(ring(), "S1", "T1")))).toBe("S1>T4 S2>T2 S3>T3 S4>T1 T1>S2 T2>S3 T3>S1 T4>S4");
  });
  it("opens and closes branches", () => {
    let b = ok(openBranch(ring(), "S2"));
    expect(waysOf(b.sequence!).get("S2")).toEqual(["T2", "T4"]);
    b = ok(lead(b, "T4", "S3"));
    expect(backOf(waysOf(b.sequence!)).get("S3")!.sort()).toEqual(["T2", "T4"]);
    b = ok(shift(b, "T4", -1));
    // The CPU asks the leftmost one first.
    const list = b.sequence!.transitions.map((x) => x.number);
    expect(list.indexOf(4)).toBeLessThan(list.indexOf(2));
    let s = ok(openBranch(ring(), "T1"));
    s = ok(lead(s, "S4", "T2"));
    expect(backOf(waysOf(s.sequence!)).get("T2")!.sort()).toEqual(["S2", "S4"]);
  });
  it("heals the line when something is taken out", () => {
    expect(ways(ok(remove(ring(), ["S2"])))).toBe("S1>T1 S3>T3 T1>S3 T3>S1");
    expect(ways(ok(remove(ring(), ["T1"])))).toBe("S1>T2 S3>T3 T2>S3 T3>S1");
    const first = ok(remove(ring(), ["S1"]));
    expect(first.sequence!.steps.filter((s) => s.init).map((s) => s.number)).toEqual([2]);
    expect(remove(start(), ["S1"])).toHaveProperty("why");
    // A step with something in it does not go away by itself.
    const full = edit(ring(), "S2", { actions: [["N", "#a"]] });
    expect(remove(full, ["T1"])).toHaveProperty("why");
    expect(ways(ok(remove(full, ["T1", "S2"])))).toBe("S1>T2 S3>T3 T2>S3 T3>S1");
  });
  it("takes a branch away with all that hangs on it", () => {
    let b = ok(openBranch(ring(), "S2"));
    b = ok(insertPair(b, "T4"));
    expect(ways(ok(remove(b, ["T4", "S4"])))).toBe(ways(ring()));
  });
  it("moves and copies a step with its transition", () => {
    expect(waysOf(ok(move(ring(), "S2", "T3")).sequence!).get("T3")).toEqual(["S2"]);
    expect(move(ring(), "S2", "S2")).toHaveProperty("why");
    const clip = pick(edit(ring(), "S2", { actions: [["S1 ON", "Step2"]] }), new Set(["S2", "T2"]))!;
    const b = ok(paste(ring(), clip, "T3"));
    expect(b.sequence!.steps.map((s) => s.name)).toEqual(["Step1", "Step2", "Step3", "Step2_1"]);
    expect(b.sequence!.steps[3]!.actions).toEqual([["S1 ON", "Step2_1"]]);
    expect(waysOf(b.sequence!).get("T4")).toEqual(["S1"]);
  });
  it("renames also where the name is used, and keeps the place in the instance", () => {
    let b = edit(ring(), "S1", { actions: [["S1 OFF", "Step2"], ["N", "#Step2.X := TRUE;"]] });
    b = ok(rename(b, "S2", "Fill"));
    expect(b.sequence!.steps[0]!.actions).toEqual([["S1 OFF", "Fill"], ["N", "#Fill.X := TRUE;"]]);
    expect(b.sections.find((s) => s.name === "Static")!.members.map((m) => m.name)).toContain("Fill");
    expect(rename(b, "S1", "fill")).toHaveProperty("why");
  });
  it("numbers from the top, and begins somewhere", () => {
    const b = ok(renumber(ok(insertPair(ring(), "T1"))));
    expect(waysOf(b.sequence!).get("T1")).toEqual(["S2"]);
    expect(b.sequence!.steps[1]!.name).toBe("Step4");
    expect(setInit(b, "S1", false)).toHaveProperty("why");
  });
  it("only adds one of them at an open end", () => {
    const b = ok(insertOne(start(), "T1"));
    expect(ways(b)).toBe("S1>T1 S2> T1>S2");
    expect(insertOne(b, "T1")).toHaveProperty("why");
    expect(ways(ok(finish(b, "S2")))).toBe("S1>T1 S2>T2 T1>S2 T2>");
  });

  it("stays in order whatever is done", () => {
    let seed = 7;
    const random = (n: number) => ((seed = (seed * 48271) % 2147483647), seed % n);
    let b = start();
    for (let i = 0; i < 1500; i++) {
      const keys = [...waysOf(b.sequence!).keys()];
      const [k, other] = [keys[random(keys.length)]!, keys[random(keys.length)]!];
      const before = JSON.stringify(b);
      const work = [
        () => insertPair(b, k), () => insertOne(b, k), () => openBranch(b, k), () => lead(b, k, other), () => finish(b, k), () => remove(b, [k]), () => remove(b, [k, other]),
        () => move(b, k, other), () => shift(b, k, 1), () => paste(b, pick(b, new Set([k, other]))!, k), () => renumber(b),
      ][random(11)]!;
      const done = work();
      expect(JSON.stringify(b)).toBe(before);
      if ("why" in done) continue;
      b = keys.length > 60 ? start() : done.body;
      const q = b.sequence!;
      const all = [...q.steps.map((s) => `S${s.number}`), ...q.transitions.map((x) => `T${x.number}`)];
      expect(new Set(all).size).toBe(all.length);
      expect(new Set([...q.steps, ...q.transitions].map((x) => x.name)).size).toBe(all.length);
      expect(q.links.every(([x, y]) => all.includes(x) && all.includes(y) && isStep(x) !== isStep(y))).toBe(true);
      expect(new Set(q.links.map(String)).size).toBe(q.links.length);
      expect(q.steps.some((s) => s.init)).toBe(true);
      expect(b.sections.find((s) => s.name === "Static")!.members.length).toBe(all.length);
      expect(withWays(q, waysOf(q))).toEqual(q);
      const plan = layoutChart(q);
      expect(plan.nodes.length).toBe(all.length);
      expect(new Set(plan.nodes.map((n) => `${n.col}|${n.row}`)).size).toBe(all.length);
      expect(plan.edges.length + plan.jumps.length).toBe(q.links.length);
      const at = new Map(plan.nodes.map((n) => [n.key, n]));
      expect(plan.edges.every((e) => at.get(e.to)!.row > at.get(e.from)!.row)).toBe(true);
      expect(plan.nodes.filter((n) => !n.lost).length).toBe(reached(q).size);
      lintSequence(q);
    }
  });
});

describe("what comes from TIA Portal", () => {
  it("reads through the branches of the file, also in a row", () => {
    const step = (number: number) => ({ number, name: `s${number}`, init: number === 1, actions: [], conditions: [] });
    const way = (number: number) => ({ number, name: `t${number}`, language: "LAD", graph: null });
    const q = { steps: [1, 2, 3].map(step), transitions: [1, 2, 3].map(way), links: [["S1", "B1"], ["B1", "T2"], ["B1", "T1"], ["T1", "B2"], ["B2", "B3"], ["B3", "S2"], ["B3", "S3"], ["T2", "S3"]] } as unknown as MirrorSequence;
    expect(waysOf(q).get("S1")).toEqual(["T2", "T1"]);
    expect(waysOf(q).get("T1")).toEqual(["S2", "S3"]);
    expect(layoutChart(q).nodes).toHaveLength(6);
  });
});

describe("actions and conditions", () => {
  it("reads and writes the head of an action", () => {
    expect(headOf("-(C)-  N")).toEqual({ interlock: true, event: "", kind: "N" });
    expect(headOf("S1")).toEqual({ interlock: false, event: "S1", kind: "N" });
    expect(headText(headOf("s0 cu"))).toBe("S0 CU");
  });
  it("tells what is missing", () => {
    const b = edit(ring(), "S1", { actions: [["ON", "Step9"], ["D", "#a"], ["XX", "#a"]] });
    const texts = lintSequence(b.sequence!).filter((f) => !f.mild).map((f) => f.text);
    expect(texts).toHaveLength(4);
  });
  it("takes the interlock only with the events of TIA Portal", () => {
    const faults = (event: string) => lintSequence(edit(ring(), "S1", { actions: [[`-(C)- ${event} S`, "#a"]] }).sequence!).filter((f) => !f.mild);
    expect(["S1", "V1", "A1", ""].flatMap(faults)).toEqual([]);
    expect(["S0", "V0", "L0", "L1"].map((e) => faults(e).length)).toEqual([1, 1, 1, 1]);
  });
  it("says a condition in one line", () => {
    const graph = { parts: [{ id: 1, name: "Contact", reads: { operand: "#a" } }, { id: 2, name: "Contact", reads: { operand: "#b" }, negated: ["operand"] }, { id: 3, name: "TrCoil" }], wires: [[0, "", 1, "in"], [1, "out", 2, "in"], [2, "out", 3, "in"]] as [number, string, number, string][] };
    expect(conditionText(graph)).toBe("#a & !#b");
  });
});
