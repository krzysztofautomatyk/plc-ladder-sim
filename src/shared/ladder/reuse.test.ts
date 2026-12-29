/** Replacing addresses, copies on the next addresses and ready networks. */
import { describe, expect, it } from "vitest";
import type {
  Address,
  LadderElement,
  MemoryConfig,
  PlcProgramUnit,
  PlcSymbol,
  Rung,
} from "../types";
import { formatAddress, parseVarString } from "./address/addressFormat";
import { operandsOf } from "./address/addressMap";
import { planReplace, type ReplaceScope } from "./address/addressReplace";
import { freshNetworks, withFreeNumbers } from "./ladderClipboard";
import { rungElements } from "./ladderPlace";
import { makeCopies, nextText, planCopies, suggestSteps } from "./shiftedCopies";
import {
  fillTemplate,
  makeTemplate,
  parseTemplates,
  READY_NETWORKS,
  templateFields,
} from "./templates";
import { elementUses } from "./address/addressUsage";

const memory: MemoryConfig = {
  inputs: 32, outputs: 16, markers: 32, data16: 100, data32: 0, internal16: 10, timers: 8, counters: 4,
};
const at = (text: string): Address => parseVarString(text)!.address;
let ids = 0;
const no = (a: string): LadderElement => ({ type: "contact_no", id: `c${ids++}`, address: at(a) });
const coil = (a: string): LadderElement => ({ type: "coil", id: `q${ids++}`, address: at(a) });
const move = (a: string, b: string): LadderElement => ({ type: "move", id: `m${ids++}`, source: at(a), dest: at(b) });
const ton = (n: number, done?: string): LadderElement => ({
  type: "ton", id: `t${ids++}`, preset_ms: 1000, timer_index: n, done_address: done ? at(done) : null,
});
const rung = (id: string, comment: string, ...elements: Rung["elements"]): Rung => ({
  id, comment, enabled: true, or_branches: [], elements,
});
const unit = (id: string, ...rungs: Rung[]): PlcProgramUnit => ({
  id, name: id.toUpperCase(), kind: "program", description: "", calls: [],
  program: { name: id, version: "1", description: "", metadata: {}, rungs },
});
const tag = (name: string, a: string, comment = ""): PlcSymbol => ({
  id: `s_${name}`, name, ...at(a), data_type: "bool", comment, address_display: a,
}) as PlcSymbol;
const text = (rungs: Rung[]) =>
  rungs.map((r) => rungElements(r).flatMap(elementUses).map((u) => formatAddress(u.address)).join(" "));

describe("replacing an address", () => {
  const a = unit("a", rung("a1", "", no("M10"), ton(0), coil("Q0")), rung("a2", "", no("M10"), no("T0"), move("TV0", "R10")));
  const b = unit("b", rung("b1", "", no("M10"), no("R10.3"), coil("M20")));
  const plan = (from: string, to: string, scope: ReplaceScope = {}, symbols: PlcSymbol[] = []) =>
    planReplace([a, b], at(from), at(to), scope, symbols, memory);

  it("changes every place in the project and lists them first", () => {
    const p = plan("M10", "M11");
    expect(p.error).toBe("");
    expect(p.places.map((x) => `${x.programName} ${x.network} ${x.before}→${x.after}`)).toEqual([
      "A 1 M10→M11", "A 2 M10→M11", "B 1 M10→M11",
    ]);
    expect(text(p.changes.get("a")!)[0]).toBe("M11 T0 Q0");
    expect(text(a.program.rungs)[0]).toBe("M10 T0 Q0");
  });

  it("stays in the chosen part and says what is left", () => {
    const p = plan("M10", "M11", { programId: "a", rungIds: ["a1"] });
    expect([...p.changes.keys()]).toEqual(["a"]);
    expect(p.places).toHaveLength(1);
    expect(p.notes.join()).toContain("M10 zostaje w 2 miejscach");
  });

  it("takes the bits of a register along", () => {
    expect(plan("R10", "R12").places.map((x) => x.after)).toEqual(["R12", "R12.3"]);
    expect(plan("R10.3", "M5").places.map((x) => x.before)).toEqual(["R10.3"]);
    expect(plan("R10", "M5").error).toContain("nie jest rejestrem");
  });

  it("renumbers a timer with everything that reads it", () => {
    const p = plan("T0", "T5");
    expect(p.error).toBe("");
    expect(text(p.changes.get("a")!)).toEqual(["M10 T5 Q0", "M10 T5 TV5 R10"]);
    expect(plan("TV0", "TV5").places).toHaveLength(3);
    expect(plan("T0", "T8").error).toContain("poza zakresem");
  });

  it("does not give two timers one number", () => {
    const two = unit("a", rung("x", "", ton(0)), rung("y", "", ton(1)));
    expect(planReplace([two], at("T0"), at("T1"), {}, [], memory).error).toContain("T1 jest już zajęty");
  });

  it("can read another bit in place of a timer", () => {
    const p = plan("T0", "M5");
    expect(text(p.changes.get("a")!)).toEqual(["M10 T0 Q0", "M10 M5 TV0 R10"]);
    expect(p.notes[0]).toContain("zachowa swój numer");
  });

  it("refuses what cannot be written, and warns about an address in use", () => {
    expect(plan("M10", "M99").error).toContain("poza zakresem");
    expect(plan("M10", "M10").error).toContain("takie same");
    expect(plan("I7", "M1").error).toContain("nic nie używa");
    expect(plan("M10", "M20").notes.join()).toContain("M20 jest już używany w 1 miejscu: B, Network 1");
  });

  it("lets the tag go along only when the old address is no longer used", () => {
    const start = tag("Start", "M10");
    expect(plan("M10", "M11", {}, [start]).tag).toBe(start);
    expect(plan("M10", "M11", { programId: "a" }, [start]).tag).toBeNull();
    expect(plan("M10", "M11", {}, [start, tag("Inny", "M11")]).tag).toBeNull();
  });
});

describe("copies on the next addresses", () => {
  const motor = rung("m", "Silnik 1", no("I0"), no("I1"), no("I9"), ton(0), no("T0"), coil("Q0"));
  const other = rung("o", "", no("I9"), no("I4"), coil("Q5"));
  const units = [unit("a", motor, other)];

  it("finds the smallest free step and leaves common inputs alone", () => {
    expect(suggestSteps([motor], 1, units, memory)).toEqual({ "discrete:0": 2, "discrete:1": 2, "discrete:9": 0, "coil:0": 1 });
    // I4 is used by the other network, so with two copies a step of 2 no longer fits.
    expect(suggestSteps([motor], 2, units, memory)["discrete:0"]).toBe(5);
  });

  it("shifts addresses, timers, names and tags", () => {
    const steps = { "discrete:0": 2, "discrete:1": 2, "discrete:9": 0, "coil:0": 1 };
    const symbols = [tag("Start1", "I0", "Start silnika 1"), tag("Pompa", "Q0"), tag("Gotowe", "Q2")];
    const plan = planCopies({ rungs: [motor], labels: { [(motor.elements[0] as LadderElement).id]: "S1" } }, 2, steps, true, units, symbols, memory);
    expect(plan.errors).toEqual([]);
    expect(plan.notes).toEqual(["Te adresy są już zajęte: I4."]);
    expect(plan.targets["coil:0"]).toEqual(["Q1", "Q2"]);
    expect(plan.tags.map((t) => `${t.address_display} ${t.name} ${t.comment}`.trim())).toEqual([
      "I2 Start2 Start silnika 2", "Q1 Pompa_2", "I4 Start3 Start silnika 3",
    ]);
    const made = makeCopies(plan, units);
    expect(made.content.map((r) => r.comment)).toEqual(["Silnik 2", "Silnik 3"]);
    expect(text(made.content)).toEqual(["I2 I3 I9 T1 T1 Q1", "I4 I5 I9 T2 T2 Q2"]);
    expect(Object.values(made.labels)).toEqual(["S2", "S3"]);
    expect(new Set(made.content.flatMap(rungElements).map((e) => e.id)).size).toBe(12);
  });

  it("says when the memory ends or nothing differs", () => {
    const run = (steps: Record<string, number>) =>
      planCopies({ rungs: [motor], labels: {} }, 3, steps, false, units, [], memory);
    expect(run({ "coil:0": 8 }).errors[0]).toContain("Q16 jest poza zakresem");
    expect(run({}).notes[0]).toContain("wspólne");
  });

  it.each([
    ["Start1", 1, "Start2"], ["M09", 1, "M10"], ["Silnik 1 – start", 2, "Silnik 3 – start"],
    ["zasilanie 24V", 1, "zasilanie 24V"], ["Stop", 1, "Stop"],
  ])("counts %s on by %i", (from, by, to) => expect(nextText(from, by)).toBe(to));
});

describe("pasted networks", () => {
  it("read their own timer, not the one of the original", () => {
    const source = [rung("m", "", ton(0), coil("Q0")), rung("n", "", no("T0"), no("T3"), move("TV0", "R1"))];
    const { content } = freshNetworks(source, {}, [unit("a", ...source)]);
    expect(text(content)).toEqual(["T1 Q0", "T1 T3 TV1 R1"]);
  });
});

describe("free numbers", () => {
  it("move the timer together with what reads it, and keep the ids", () => {
    const blink = READY_NETWORKS.find((x) => x.id === "blink")!.rungs;
    const next = withFreeNumbers(blink, [unit("a", rung("r", "", ton(0), ton(2)))]);
    expect(text(next)).toEqual(["I0 T3 T1", "T1 T3", "T1 Q0"]);
    expect(next.flatMap(rungElements).map((e) => e.id)).toEqual(blink.flatMap(rungElements).map((e) => e.id));
  });
});

describe("ready networks", () => {
  const ctx = { symbols: [] as PlcSymbol[], memory, instanceOwner: () => null };

  it("name every address that has to be given", () => {
    for (const t of READY_NETWORKS) {
      for (const o of operandsOf(t.rungs)) expect(t.names[o.key], `${t.id} ${o.key}`).toBeTruthy();
      const known = new Set([...operandsOf(t.rungs).map((o) => o.key), ...t.rungs.flatMap(rungElements).map((e) => e.id)]);
      expect(Object.keys(t.names).filter((k) => !known.has(k))).toEqual([]);
      expect(parseTemplates([t])).toHaveLength(1);
    }
  });

  it("begin with free addresses and take what is typed", () => {
    const t = READY_NETWORKS.find((x) => x.id === "blink")!;
    const units = [unit("a", rung("r", "", no("I0"), coil("Q0")))];
    const fields = templateFields(t, units, [tag("Lampa", "Q1")], memory);
    expect(fields.map((f) => `${f.label}: ${f.text}`)).toEqual([
      "Zezwolenie: I1", "Lampka: Q2", "Czas zgaszenia: 500", "Czas świecenia: 500",
    ]);
    fields[0]!.text = "I7 Miga";
    fields[2]!.text = "2s";
    const done = fillTemplate(t, fields, ctx);
    expect(done.errors).toEqual({});
    expect(done.tags).toEqual([{ address: at("I7"), name: "Miga" }]);
    expect(text(done.rungs)).toEqual(["I7 T1 T0", "T0 T1", "T0 Q2"]);
    expect(done.rungs[0]!.elements.at(-1)).toMatchObject({ preset_ms: 2000 });
    fields[1]!.text = "Q99";
    expect(fillTemplate(t, fields, ctx).errors["coil:0"]).toContain("poza zakresem");
  });

  it("can be made from the program and read back from a file", () => {
    const saved = makeTemplate("u1", "Moje", [rung("r", "", no("I3"), no("R5.2"), move("R5", "R6"))], {}, [tag("Start", "I3", "przycisk")]);
    expect(saved.names).toEqual({ "discrete:3": "Start · przycisk" });
    expect(parseTemplates(JSON.parse(JSON.stringify([saved, { id: "x" }, null, { ...saved, rungs: [{ id: "r", comment: "", elements: [{ type: "magic", id: "z" }] }] }])))).toEqual([saved]);
    const fields = templateFields(saved, [], [], memory);
    expect(fields.map((f) => [f.kind, f.text])).toEqual([["bit", "I3"], ["word", "R5"], ["word", "R6"]]);
    fields[1]!.text = "R9";
    expect(text(fillTemplate(saved, fields, ctx).rungs)).toEqual(["I3 R9.2 R9 R6"]);
  });
});
