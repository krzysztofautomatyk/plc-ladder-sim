import { describe, expect, it } from "vitest";
import type {
  Address,
  LadderElement,
  MemorySnapshot,
  PlcProgramUnit,
  Rung,
  RungNode,
} from "../types";
import { parseVarString } from "./address/addressFormat";
import { blockingIds, whyOff, type WhyContext, type WhyReason, type WhyStep } from "./whyOff";

const at = (text: string): Address => parseVarString(text)!.address;
type Bit = "contact_no" | "contact_nc" | "contact_rising" | "coil" | "coil_negated" | "coil_set" | "coil_reset";
/** An element whose id says its type and address. */
const e = (type: Bit, a: string): LadderElement => ({ type, id: `${type}:${a}`, address: at(a) });
const no = (a: string) => e("contact_no", a);
const nc = (a: string) => e("contact_nc", a);
const ton = (n: number, preset_ms: number): LadderElement => ({ type: "ton", id: `T${n}`, timer_index: n, preset_ms });
const par = (...branches: LadderElement[][]): RungNode => ({ type: "parallel", id: "par", branches });
const rung = (id: string, elements: RungNode[], or_branches: LadderElement[][] = [], enabled = true): Rung => ({
  id, comment: "", enabled, elements, or_branches,
});

function memory(ones: string[], words: Record<string, number> = {}): MemorySnapshot {
  const m = {
    coils: Array(16).fill(false), discrete_inputs: Array(16).fill(false), memory_bits: Array(16).fill(false),
    holding_registers: Array(64).fill(0), input_registers: Array(16).fill(0), memory_words: Array(16).fill(0),
    timer_et: Array(8).fill(0), timer_q: Array(8).fill(false),
    counter_cv: Array(8).fill(0), counter_q: Array(8).fill(false),
    run_state: "run", scan_count: 1, last_scan_us: 1, cycle_ms: 20,
    program_hash: "", program_version: "", fault_code: 0, fault_message: "",
  } as unknown as Record<string, unknown[]>;
  for (const [text, value] of [...ones.map((o) => [o, 1] as const), ...Object.entries(words)]) {
    const { prefix, index } = parseVarString(text)!;
    const [bank, v] = ({
      I: ["discrete_inputs", !!value], Q: ["coils", !!value], M: ["memory_bits", !!value], R: ["holding_registers", value],
      TV: ["timer_et", value], T: ["timer_q", !!value], CV: ["counter_cv", value], C: ["counter_q", !!value],
    } as Record<string, [string, unknown]>)[prefix]!;
    m[bank]![index] = v;
  }
  return m as unknown as MemorySnapshot;
}

function ask(id: string, rungs: Rung[], ones: string[] = [], more: Partial<WhyContext> & { words?: Record<string, number>; on?: string[] } = {}) {
  const unit = (uid: string, kind: "main" | "program", calls: string[], r: Rung[]): PlcProgramUnit => ({
    id: uid, name: uid, kind, description: "", calls,
    program: { name: uid, version: "1", description: "", rungs: r, metadata: {} },
  });
  return whyOff(id, {
    programs: [unit("Main", "main", ["P"], []), unit("P", "program", [], rungs)],
    mainProgramId: "Main",
    symbols: [{ id: "s", name: "Start", area: "discrete", index: 0, data_type: "bool", comment: "", address_display: "I0" }],
    memory: memory(ones, more.words),
    forces: [], runState: "run", behind: false,
    active: (x) => (more.on ?? []).includes(x),
    ...more,
  })!;
}
const only = (steps: WhyStep[]) => steps[0] as WhyReason;

describe("the way to a coil", () => {
  it("names every contact that is wrong, with its value and where the bit is set", () => {
    const net = rung("r", [no("I0"), nc("M1"), no("I2"), e("coil", "Q0")]);
    const writer = rung("w", [no("I5"), e("coil", "M1")]);
    const why = ask("coil:Q0", [net, writer], ["M1", "I2"]);
    expect(why.works).toBe(false);
    expect(blockingIds(why.steps)).toEqual(["contact_no:I0", "contact_nc:M1"]);
    expect(only(why.steps).title).toBe("Styk zwierny (NO) I0 Start");
    expect(only(why.steps).text).toBe("I0 = 0, a ten styk przewodzi przy 1. To wejście: przełącz je w Watch albo w symulacji.");
    const second = why.steps[1] as WhyReason;
    expect(second.text).toBe("M1 = 1, a ten styk przewodzi przy 0.");
    expect(second.places.map((p) => p.text)).toEqual(["P · Network 2 · Cewka"]);
  });

  it("says when no network writes the bit", () => {
    const why = ask("coil:Q0", [rung("r", [no("M3"), e("coil", "Q0")])]);
    expect(only(why.steps).text).toContain("Żadna sieć nie zapisuje M3.");
  });

  it("asks for one branch of a parallel group, and is quiet when one conducts", () => {
    const net = rung("r", [nc("I1"), e("coil", "Q0")], [[no("I0")], [no("Q0"), no("I3")]]);
    const off = ask("coil:Q0", [net]);
    expect(off.steps).toHaveLength(1);
    expect((off.steps[0] as { branches: WhyStep[][] }).branches.map(blockingIds)).toEqual([
      ["contact_no:I0"], ["contact_no:Q0", "contact_no:I3"],
    ]);
    expect(blockingIds(ask("coil:Q0", [net], ["I0", "I1"], { on: ["contact_no:I0"] }).steps)).toEqual(["contact_nc:I1"]);
  });

  it("follows only the branch in which the element stands", () => {
    const net = rung("r", [no("I0"), par([no("I1"), no("I2")], [no("I3")]), e("coil", "Q0")]);
    expect(blockingIds(ask("contact_no:I2", [net]).steps)).toEqual(["contact_no:I0", "contact_no:I1", "contact_no:I2"]);
  });

  it("trusts the scan more than the image after it", () => {
    const net = rung("r", [no("M1"), e("coil", "Q0")]);
    const text = only(ask("coil:Q0", [net], ["M1"]).steps).text;
    expect(text).toContain("M1 zmienia się w trakcie skanu");
    expect(ask("coil:Q0", [net], ["Q0"], { on: ["contact_no:M1", "coil:Q0"] })).toMatchObject({ works: true, steps: [] });
  });

  it("does not claim a value that the window does not get", () => {
    const net = rung("r", [no("M900"), no("M901"), e("coil", "Q0")]);
    expect(blockingIds(ask("coil:Q0", [net]).steps)).toEqual(["contact_no:M900"]);
  });
});

describe("blocks", () => {
  const net = rung("r", [no("I0"), ton(1, 2000), e("coil", "Q0")]);

  it("shows the time of a timer that counts, and what it waits for before", () => {
    const counts = ask("coil:Q0", [net], ["I0"], { on: ["contact_no:I0"], words: { TV1: 1200 } });
    expect(only(counts.steps).text).toBe("Odmierza czas: 1.2 s z 2 s.");
    const waits = ask("coil:Q0", [net]);
    expect(blockingIds(waits.steps)).toEqual(["contact_no:I0"]);
    expect((waits.steps[1] as WhyReason).text).toBe("Gdy dostanie zasilanie, odliczy 2 s.");
  });

  it("forgets what stands before a block that gives Q itself", () => {
    const tof: LadderElement = { type: "tof", id: "tof", timer_index: 2, preset_ms: 5000 };
    const why = ask("coil:Q0", [rung("r", [no("I0"), tof, no("I1"), e("coil", "Q0")])], [], { on: ["tof"] });
    expect(blockingIds(why.steps)).toEqual(["contact_no:I1"]);
  });

  it("tells a counter that still counts from one held by its reset", () => {
    const ctu: LadderElement = { type: "ctu", id: "ctu", counter_index: 0, preset: 5, reset_address: at("I3") };
    const rungs = [rung("r", [no("I0"), ctu, e("coil", "Q0")])];
    expect(only(ask("coil:Q0", rungs, [], { words: { CV0: 3 } }).steps).text).toMatch(/^Zliczył 3 z 5\./);
    expect(only(ask("coil:Q0", rungs, ["I3"]).steps).text).toBe("Wejście R (I3) = 1 kasuje blok i trzyma Q = 0.");
  });

  it("knows a pulse that is over from one that has not begun", () => {
    const tp: LadderElement = { type: "tp", id: "tp", timer_index: 1, preset_ms: 2000 };
    const rungs = [rung("r", [no("I0"), tp, e("coil", "Q0")])];
    const over = ask("coil:Q0", rungs, ["I0"], { on: ["contact_no:I0"], words: { TV1: 2000 } });
    expect(only(over.steps).text).toMatch(/^Impuls się skończył/);
    expect(ask("coil:Q0", rungs).steps.at(-1)).toMatchObject({ text: "Gdy dostanie zasilanie, da impuls o długości 2 s.", waits: true });
  });

  it("names the input that counts down", () => {
    const ctud: LadderElement = { type: "ctud", id: "ctud", counter_index: 0, preset: 5, down_address: at("I1") };
    const rungs = [rung("r", [no("I0"), ctud, e("coil", "Q0")])];
    expect(only(ask("coil:Q0", rungs, [], { words: { CV0: 3 } }).steps).text).toBe(
      "Zliczył 3 z 5. Załączenie zasilania dodaje 1, I1 odejmuje 1.",
    );
  });

  it("compares numbers below zero", () => {
    const cmp: LadderElement = { type: "compare", id: "cmp", op: "gt", data_type: "int", a: at("R1"), b: at("R2") };
    const why = ask("coil:Q0", [rung("r", [cmp, e("coil", "Q0")])], [], { words: { R1: 65535, R2: 1 } });
    expect(only(why.steps).text).toContain("Teraz R1 = -1, a R2 = 1.");
  });

  it("shows both values of a compare", () => {
    const cmp: LadderElement = { type: "compare", id: "cmp", op: "ge", a: at("R1"), b: at("R2") };
    const rungs = [rung("r", [cmp, e("coil", "Q0")])];
    const why = ask("coil:Q0", rungs, [], { words: { R1: 12, R2: 20 } });
    expect(only(why.steps).text).toContain("Warunek R1 ≥ R2 nie jest spełniony. Teraz R1 = 12, a R2 = 20.");
    expect(ask("cmp", rungs, [], { words: { R1: 20, R2: 20 }, on: ["cmp"] }).works).toBe(true);
  });
});

describe("reasons outside the network", () => {
  const net = rung("r", [no("I0"), e("coil", "Q0")]);
  const texts = (why: ReturnType<typeof ask>) => why.notes.map((n) => n.text).join("\n");

  it("finds the coil that overwrites this one", () => {
    const why = ask("coil:Q0", [net, rung("s", [no("I1"), e("coil_reset", "Q0")])], ["I0"], { on: ["contact_no:I0", "coil:Q0"] });
    expect(why).toMatchObject({ works: false, steps: [] });
    expect(why.notes[0]!.text).toContain("Ta cewka ma zasilanie, ale Q0 = 0");
    expect(why.notes[0]!.places![0]!.text).toBe("P · Network 2 · Kasuj (RESET) (bez zasilania)");
  });

  it("names a force, STOP, a disabled network, an uncalled program and edits not loaded", () => {
    expect(ask("coil:Q0", [net], [], { forces: [{ area: "coil", index: 0, value: 0 }] }).notes[0]).toMatchObject({
      text: "Q0 jest wymuszone na 0. Program tego nie zmieni.", action: "release",
    });
    expect(texts(ask("coil:Q0", [net], [], { runState: "stop" }))).toContain("PLC stoi");
    expect(texts(ask("coil:Q0", [rung("r", net.elements, [], false)]))).toContain("Ta sieć jest wyłączona");
    expect(ask("coil:Q0", [net], [], { behind: true }).notes[0]!.action).toBe("load");
    const programs = [
      { id: "Main", name: "Main", kind: "main", description: "", calls: [], program: { name: "", version: "1", description: "", rungs: [], metadata: {} } },
      { id: "P", name: "P", kind: "program", description: "", calls: [], program: { name: "", version: "1", description: "", rungs: [net], metadata: {} } },
    ] as PlcProgramUnit[];
    expect(texts(ask("coil:Q0", [], [], { programs }))).toContain("Programu P nic nie wywołuje");
  });

  it("knows that SET keeps its bit without power", () => {
    const set = rung("r", [no("I0"), e("coil_set", "Q0")]);
    expect(ask("coil_set:Q0", [set], ["Q0"])).toMatchObject({ works: true, summary: "Q0 = 1. Bit jest zapamiętany i czeka na RESET." });
    expect(ask("coil_set:Q0", [set]).works).toBe(false);
  });
});
