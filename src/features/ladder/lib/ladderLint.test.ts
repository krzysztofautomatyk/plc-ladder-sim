import { describe, expect, it } from "vitest";
import type { LadderElement, MemoryConfig, PlcProgramUnit, Rung } from "../../../shared/lib/types";
import { makeParallelGroup } from "./ladderEdit";
import { lintPrograms } from "./ladderLint";

const memory: MemoryConfig = {
  inputs: 16, outputs: 16, markers: 16, data16: 100, data32: 0, internal16: 10, timers: 64, counters: 64,
};
const c = (id: string, index = 0): LadderElement => ({ type: "contact_no", id, address: { area: "discrete", index } });
const ton = (id: string, timer_index: number): LadderElement => ({ type: "ton", id, preset_ms: 1, timer_index });
const rung = (id: string, over: Partial<Rung> = {}): Rung => ({
  id, comment: "", enabled: true, elements: [c(`${id}_c`)], or_branches: [], ...over,
});
const unit = (id: string, ...rungs: Rung[]): PlcProgramUnit => ({
  id, name: id, kind: "program", description: "", calls: [],
  program: { name: id, version: "1", description: "", rungs, metadata: {} },
});
const found = (units: PlcProgramUnit[], called?: Set<string>) =>
  lintPrograms(units, memory, called).map((i) => [i.programId, i.network, i.elementId, i.text] as const);

describe("faults shown while the program is edited", () => {
  it("is silent about a good program and a disabled network", () => {
    expect(found([unit("A", rung("r"), rung("off", { elements: [], enabled: false }))])).toEqual([]);
  });

  it("finds empty networks and branches", () => {
    const out = found([
      unit(
        "A",
        rung("r1", { elements: [] }),
        rung("r2", { or_branches: [[c("x")], []] }),
        rung("r3", { elements: [makeParallelGroup("p", [[c("y")], []])] }),
      ),
    ]);
    expect(out.map(([, n, id]) => [n, id])).toEqual([[1, null], [2, null], [3, "p"]]);
  });

  it("finds a number used twice, also in another program that runs", () => {
    const units = [unit("A", rung("r", { elements: [ton("t1", 0)] })), unit("B", rung("s", { elements: [ton("t2", 0)] }))];
    expect(found(units)).toEqual([["B", 1, "t2", "T0 jest już zajęty: A, Network 1. Zmień numer."]]);
    expect(found(units, new Set(["A"]))).toEqual([]);
  });

  it("finds a bit used as a word and an address outside the allocation", () => {
    const move: LadderElement = {
      type: "move", id: "m", source: { area: "holding", index: 1, bit: 3 }, dest: { area: "holding", index: 2 },
    };
    const out = found([unit("A", rung("r", { elements: [c("far", 99), move] }))]);
    expect(out.map(([, , id]) => id)).toEqual(["far", "m"]);
  });
});
