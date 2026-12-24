import { describe, it, expect } from "vitest";
import { createDemoProgram } from "../../../shared/lib/demoProgram";
import { createWaterTankProgram } from "../../../shared/lib/waterTankProgram";
import type { LadderElement, LadderProgram, Rung, RungNode } from "../../../shared/lib/types";
import { instanceNumberError, withFreeInstanceNumber } from "./instanceNumbers";

type TimerKind = "ton" | "tof" | "rto";
type CounterKind = "ctu" | "ctd";

const timer = (type: TimerKind, timer_index: number): LadderElement => ({
  type,
  id: `${type}_${timer_index}`,
  preset_ms: 100,
  timer_index,
  done_address: { area: "coil", index: 1 },
});

const counter = (type: CounterKind, counter_index: number): LadderElement => ({
  type,
  id: `${type}_${counter_index}`,
  preset: 5,
  counter_index,
});

const rung = (
  elements: RungNode[],
  or_branches: LadderElement[][] = [],
  enabled = true
): Rung => ({ id: "r", comment: "", enabled, elements, or_branches });

const program = (...rungs: Rung[]): LadderProgram => ({
  name: "P",
  version: "1.0.0",
  description: "",
  rungs,
  metadata: {},
});

const numberOf = (el: LadderElement): number | undefined => {
  if ("timer_index" in el) return el.timer_index;
  if ("counter_index" in el) return el.counter_index;
  return undefined;
};

const elementsOf = (p: LadderProgram): LadderElement[] =>
  p.rungs.flatMap((r) => [
    ...r.elements.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n])),
    ...r.or_branches.flat(),
  ]);

describe("withFreeInstanceNumber", () => {
  it.each([
    timer("ton", 9),
    timer("tof", 9),
    timer("rto", 9),
    counter("ctu", 9),
    counter("ctd", 9),
  ])("gives $type the number 0 in an empty program", (element) => {
    expect(numberOf(withFreeInstanceNumber(element, program()))).toBe(0);
  });

  it.each(["ton", "tof", "rto"] as const)(
    "gives %s the first gap in the shared timer pool",
    (kind) => {
      const p = program(rung([timer("ton", 0), timer("tof", 2)]));

      expect(numberOf(withFreeInstanceNumber(timer(kind, 0), p))).toBe(1);
    }
  );

  it.each(["ctu", "ctd"] as const)("gives %s the first gap in the shared counter pool", (kind) => {
    const p = program(rung([counter("ctu", 0), counter("ctd", 2)]));

    expect(numberOf(withFreeInstanceNumber(counter(kind, 0), p))).toBe(1);
  });

  it("keeps timers and counters in separate pools", () => {
    const timers = program(rung([timer("ton", 0)]));
    const counters = program(rung([counter("ctu", 0)]));

    expect(numberOf(withFreeInstanceNumber(counter("ctu", 7), timers))).toBe(0);
    expect(numberOf(withFreeInstanceNumber(timer("ton", 7), counters))).toBe(0);
  });

  it("counts numbers in disabled networks, OR branches and parallel groups", () => {
    const p = program(
      rung([timer("ton", 0)], [], false),
      rung([], [[timer("tof", 1)]]),
      rung([{ type: "parallel", id: "par", branches: [[], [timer("rto", 2)]] }])
    );

    expect(numberOf(withFreeInstanceNumber(timer("ton", 0), p))).toBe(3);
  });

  it("returns 256 when 0-255 are taken, which the range check rejects", () => {
    const p = program(rung(Array.from({ length: 256 }, (_, i) => timer("ton", i))));

    expect(numberOf(withFreeInstanceNumber(timer("ton", 0), p))).toBe(256);
  });

  it.each<LadderElement>([
    { type: "contact_no", id: "c", address: { area: "discrete", index: 0 } },
    {
      type: "move",
      id: "m",
      source: { area: "holding", index: 0 },
      dest: { area: "holding", index: 1 },
    },
  ])("returns a $type unchanged", (element) => {
    expect(withFreeInstanceNumber(element, program(rung([timer("ton", 0)])))).toBe(element);
  });

  it("modifies neither the element nor the program and keeps the other fields", () => {
    const element = timer("ton", 0);
    const p = program(rung([timer("ton", 0)], [[counter("ctu", 0)]]));
    const elementBefore = structuredClone(element);
    const programBefore = structuredClone(p);

    const result = withFreeInstanceNumber(element, p);

    expect(element).toEqual(elementBefore);
    expect(p).toEqual(programBefore);
    expect(result).toEqual({ ...elementBefore, timer_index: 1 });
  });

  it.each([
    ["Demo", createDemoProgram()],
    ["Water Tank", createWaterTankProgram()],
  ])("finds no number used twice in the %s program", (_name, p) => {
    for (const field of ["timer_index", "counter_index"] as const) {
      const used = elementsOf(p).flatMap((el) => (field in el ? [numberOf(el)] : []));

      expect(used.length).toBeGreaterThan(0);
      expect(new Set(used).size).toBe(used.length);
    }
  });
});

describe("instanceNumberError", () => {
  const other = (type: TimerKind, n: number): LadderElement => ({
    ...timer(type, n),
    id: "other",
  });

  it("names the network, the element and a free number for a taken timer number", () => {
    const edited = other("ton", 0);
    const p = program(rung([edited]), rung([timer("tof", 14)]));
    expect(instanceNumberError(edited, 14, p)).toBe(
      "Timer T14 is already used in network 1 by element tof_14. First free: T1."
    );
  });

  it("finds a taken number in OR branches, parallel groups and disabled networks", () => {
    const edited = other("ton", 9);
    const inOr = rung([], [[timer("rto", 3)]]);
    const inParallel = rung([{ type: "parallel", id: "g", branches: [[timer("tof", 4)]] }]);
    const disabled = rung([timer("ton", 5)], [], false);
    const p = program(rung([edited]), inOr, inParallel, disabled);
    for (const n of [3, 4, 5]) {
      expect(instanceNumberError(edited, n, p)).toContain(`Timer T${n} is already used`);
    }
  });

  it("lets an element keep its own number and take an unused one", () => {
    const edited = timer("ton", 2);
    const p = program(rung([edited]));
    expect(instanceNumberError(edited, 2, p)).toBeNull();
    expect(instanceNumberError(edited, 7, p)).toBeNull();
  });

  it("keeps the timer and counter pools apart", () => {
    const edited = counter("ctu", 1);
    const p = program(rung([edited, timer("ton", 6), counter("ctd", 8)]));
    expect(instanceNumberError(edited, 6, p)).toBeNull();
    expect(instanceNumberError(edited, 8, p)).toBe(
      "Counter C8 is already used in network 0 by element ctd_8. First free: C0."
    );
  });
});
