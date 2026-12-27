import { describe, expect, it } from "vitest";
import type {
  Address,
  LadderElement,
  PlcProgramUnit,
  PlcSymbol,
  Rung,
} from "../../../shared/lib/types";
import {
  collectProgramUsage,
  isAreaIndexUsed,
  searchProgramUsage,
} from "./addressUsage";
import { counterValueAddress, timerValueAddress } from "./addressFormat";

const I = (n: number): Address => ({ area: "discrete", index: n });
const Q = (n: number): Address => ({ area: "coil", index: n });
const M = (n: number): Address => ({ area: "memory_bit", index: n });
const R = (n: number, bit?: number): Address =>
  bit == null ? { area: "holding", index: n } : { area: "holding", index: n, bit };
const MR = (n: number, bit?: number): Address =>
  bit == null ? { area: "memory_word", index: n } : { area: "memory_word", index: n, bit };

function rung(id: string, comment: string, elements: Rung["elements"], or: LadderElement[][] = [], enabled = true): Rung {
  return { id, comment, enabled, elements, or_branches: or };
}

function unit(id: string, name: string, kind: "main" | "program", rungs: Rung[], metadata: Record<string, string> = {}): PlcProgramUnit {
  return {
    id,
    name,
    kind,
    description: "",
    calls: [],
    program: { name, version: "1.0.0", description: "", rungs, metadata },
  };
}

const programs: PlcProgramUnit[] = [
  unit("main", "Main", "main", []),
  unit(
    "prog_a",
    "Pump",
    "program",
    [
      rung(
        "r1",
        "Start pump",
        [
          { type: "contact_no", id: "c_i0", address: I(0) },
          { type: "contact_nc", id: "c_r20", address: R(20, 3) },
          { type: "coil", id: "q0", address: Q(2) },
        ],
        [[{ type: "contact_rising", id: "c_or", address: M(4) }]],
      ),
      rung(
        "r2",
        "Math and move",
        [
          { type: "math", id: "m1", op: "add", a: R(1), b: R(2), dest: MR(5) },
          { type: "move", id: "mv1", source: MR(5, 2), dest: R(30) },
          { type: "compare", id: "cmp1", op: "ge", a: R(30), b: R(31) },
        ],
      ),
      rung("r3", "Disabled", [{ type: "coil_set", id: "q3", address: Q(7) }], [], false),
    ],
    { "lbl:q0": "PUMP_RUN" },
  ),
  unit("prog_b", "Timers", "program", [
    rung("t1", "Timer and counter", [
      {
        type: "ton",
        id: "ton0",
        preset_ms: 500,
        timer_index: 2,
        done_address: Q(5),
      },
      {
        type: "rto",
        id: "rto1",
        preset_ms: 500,
        timer_index: 3,
        done_address: M(8),
        reset_address: I(9),
      },
      {
        type: "ctu",
        id: "ctu4",
        preset: 10,
        counter_index: 4,
        done_address: Q(6),
        reset_address: I(10),
      },
      {
        type: "ctd",
        id: "ctd5",
        preset: 10,
        counter_index: 5,
        done_address: null,
        load_address: I(11),
      },
      {
        type: "parallel",
        id: "par1",
        branches: [
          [{ type: "contact_no", id: "p_a", address: M(12) }],
          [{ type: "contact_falling", id: "p_b", address: R(40, 1) }],
        ],
      },
      { type: "coil_negated", id: "qneg", address: Q(8) },
      { type: "coil_reset", id: "qrst", address: Q(9) },
      { type: "wire", id: "w1" },
    ]),
  ]),
];

const symbols: PlcSymbol[] = [
  {
    id: "s1",
    name: "Start_PB",
    area: "discrete",
    index: 0,
    data_type: "bool",
    comment: "Start push button",
    address_display: "I0",
  },
  {
    id: "s2",
    name: "Level",
    area: "holding",
    index: 20,
    data_type: "word",
    comment: "Wet well level",
    address_display: "R20",
  },
  {
    id: "s3",
    name: "Lamp",
    area: "coil",
    index: 2,
    data_type: "bool",
    comment: "Run lamp",
    address_display: "Q2",
  },
];

describe("program address usage", () => {
  it("collects contacts, coils, OR branches, parallel groups and FB operands", () => {
    const usage = collectProgramUsage(programs);
    const find = (programId: string, elementId: string, role?: string) =>
      usage.usages.find(
        (u) =>
          u.programId === programId &&
          u.elementId === elementId &&
          (role == null || u.role === role),
      );

    expect(find("prog_a", "c_i0")).toMatchObject({
      programName: "Pump",
      rungId: "r1",
      network: 1,
      rungComment: "Start pump",
      role: "NO contact",
      addressDisplay: "I0",
    });
    expect(find("prog_a", "c_or")?.rungComment).toBe("Start pump");
    expect(find("prog_a", "q0")?.elementLabel).toBe("PUMP_RUN");
    expect(find("prog_a", "m1", "MATH ADD A")?.address).toEqual(R(1));
    expect(find("prog_a", "m1", "MATH ADD B")?.address).toEqual(R(2));
    expect(find("prog_a", "m1", "MATH ADD result")?.address).toEqual(MR(5));
    expect(find("prog_a", "mv1", "MOVE source")?.addressDisplay).toBe("MR5.2");
    expect(find("prog_a", "mv1", "MOVE destination")?.address).toEqual(R(30));
    expect(find("prog_a", "cmp1", "Compare A")?.address).toEqual(R(30));
    expect(find("prog_a", "cmp1", "Compare B")?.address).toEqual(R(31));
    expect(find("prog_a", "q3")).toMatchObject({ rungId: "r3", rungEnabled: false });

    expect(find("prog_b", "p_b")?.role).toBe("Falling edge contact");
    expect(find("prog_b", "ton0", "Timer T2 instance")?.addressDisplay).toBe("T2");
    expect(find("prog_b", "ton0", "Done output")?.addressDisplay).toBe("Q5");
    expect(find("prog_b", "rto1", "Reset input")?.addressDisplay).toBe("I9");
    expect(find("prog_b", "ctu4", "Counter C4 instance")?.addressDisplay).toBe("C4");
    expect(find("prog_b", "ctu4", "Reset input")?.addressDisplay).toBe("I10");
    expect(find("prog_b", "ctd5", "Load input")?.addressDisplay).toBe("I11");
    expect(find("prog_b", "ctd5", "Done output")).toBeUndefined();
    expect(find("prog_b", "qneg")?.role).toBe("Negated coil");
    expect(find("prog_b", "qrst")?.role).toBe("Reset coil");
    expect(usage.usages.some((u) => u.elementId === "w1")).toBe(false);
  });

  it("collects unique sorted area indexes for Process image filtering", () => {
    const usage = collectProgramUsage(programs);
    expect(usage.byArea.discrete).toEqual([0, 9, 10, 11]);
    // Q5 is used by both TON done and coil in another program only once.
    expect(usage.byArea.coil).toEqual([2, 5, 6, 7, 8, 9]);
    expect(usage.byArea.memory_bit).toEqual([4, 8, 12]);
    // R20.3 contributes word R20; timer/counter banks are collected by base index.
    expect(usage.byArea.holding).toContain(20);
    expect(usage.byArea.holding).toContain(30);
    expect(usage.byArea.holding).toContain(40);
    expect(isAreaIndexUsed(usage, "holding", 20)).toBe(true);
    expect(isAreaIndexUsed(usage, "holding", 21)).toBe(false);
    expect(usage.byArea.memory_word).toEqual([5]);
    expect(usage.byArea.input_reg).toEqual([]);
  });

  it("searches addresses exactly, with word queries including their bits", () => {
    const usage = collectProgramUsage(programs);

    const r20 = searchProgramUsage(usage, "r20");
    expect(r20.map((u) => [u.programId, u.elementId, u.addressDisplay])).toEqual([
      ["prog_a", "c_r20", "R20.3"],
    ]);

    const r20bit = searchProgramUsage(usage, "R20.3");
    expect(r20bit).toHaveLength(1);
    expect(r20bit[0].elementId).toBe("c_r20");

    // A whole-word instruction on R30 also serves a search for bit R30.4.
    const r30bit = searchProgramUsage(usage, "R30.4");
    expect(r30bit.map((u) => u.elementId)).toEqual(["mv1", "cmp1"]);

    // Numeric queries do not fall back to substring matches (R2 must not find R20).
    expect(searchProgramUsage(usage, "R2").map((u) => u.elementId)).toEqual(["m1"]);

    // Timer addresses match the timer block instance; direct contacts on T2 would match too.
    const t2 = searchProgramUsage(usage, "T2");
    expect(t2.map((u) => u.elementId)).toEqual(["ton0"]);
    expect(t2.map((u) => u.role)).toEqual(["Timer T2 instance"]);
    expect(searchProgramUsage(usage, "TV2").some((u) => u.elementId === "ton0")).toBe(false);

    // Counter bank alias resolves to the counter instance too.
    expect(searchProgramUsage(usage, "C4").map((u) => u.role)).toEqual([
      "Counter C4 instance",
    ]);
    expect(timerValueAddress(2)).toEqual({ area: "holding", index: 2052 });
    expect(counterValueAddress(4)).toEqual({ area: "holding", index: 3080 });
  });

  it("searches tag names, comments and free text", () => {
    const usage = collectProgramUsage(programs);

    expect(searchProgramUsage(usage, "Start_PB", symbols).map((u) => u.elementId)).toEqual([
      "c_i0",
    ]);
    expect(searchProgramUsage(usage, "start", symbols).map((u) => u.elementId)).toEqual([
      "c_i0",
    ]);
    expect(searchProgramUsage(usage, "Wet well", symbols).map((u) => u.elementId)).toEqual([
      "c_r20",
    ]);
    expect(searchProgramUsage(usage, "PUMP_RUN", symbols).map((u) => u.elementId)).toEqual([
      "q0",
    ]);
    expect(searchProgramUsage(usage, "math and move").map((u) => u.elementId)).toContain("m1");
    expect(searchProgramUsage(usage, "MOVE source").map((u) => u.elementId)).toEqual(["mv1"]);
    expect(searchProgramUsage(usage, "", symbols)).toEqual([]);
    expect(searchProgramUsage(usage, "does-not-exist", symbols)).toEqual([]);
  });
});
