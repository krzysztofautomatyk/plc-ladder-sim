import { describe, expect, it } from "vitest";
import type { LadderElement, MemoryConfig, PlcSymbol } from "../../../shared/lib/types";
import {
  convertElement, fieldText, parseTime, timeText, writeField, writeFields, type FieldContext,
} from "./elementFields";
import { suggestAddresses } from "./addressSuggest";

const memory: MemoryConfig = {
  inputs: 16, outputs: 16, markers: 16, data16: 100, data32: 0, internal16: 10, timers: 4, counters: 4,
};
const tag = (name: string, area: PlcSymbol["area"], index: number, comment = ""): PlcSymbol => ({
  id: name, name, area, index, comment, data_type: "bool", address_display: "",
});
const symbols = [tag("Motor_Run", "coil", 0, "Silnik"), tag("Stop", "discrete", 1), tag("Setpoint", "holding", 40)];
const ctx: FieldContext = {
  symbols, memory, instanceOwner: (_el, n) => (n === 2 ? "Main, Network 1" : null),
};
const contact: LadderElement = { type: "contact_no", id: "c", address: { area: "discrete", index: 0 } };
const ton: LadderElement = {
  type: "ton", id: "t", preset_ms: 1000, timer_index: 0, done_address: { area: "coil", index: 1 },
};
const move: LadderElement = {
  type: "move", id: "m", source: { area: "holding", index: 1 }, dest: { area: "holding", index: 2 },
};
const write = (el: LadderElement, key: string, text: string) => {
  const r = writeField(el, key, text, ctx);
  return r.ok ? fieldText(r.element, key) : `! ${r.error}`;
};

describe("typing a value of an instruction", () => {
  it.each<[LadderElement, string, string, string]>([
    [contact, "address", " i7 ", "I7"],
    [contact, "address", "motor_run", "Q0"],
    [contact, "address", "R1.5", "R1.5"],
    [contact, "address", "T0", "T0"],
    [move, "source", "Setpoint", "R40"],
    [move, "source", "TV0", "TV0"],
    [ton, "preset_ms", "2s", "2000"],
    [ton, "timer_index", "t3", "T3"],
    [ton, "timer_index", "1", "T1"],
    [ton, "done_address", "", ""],
  ])("accepts %#", (el, key, text, expected) => {
    expect(write(el, key, text)).toBe(expected);
  });

  it.each<[LadderElement, string, string, RegExp]>([
    [contact, "address", "", /wpisz wartość/],
    [contact, "address", "xyz", /Nie ma takiego adresu ani tagu: „xyz”/],
    [contact, "address", "I16", /poza zakresem 0–15/],
    [move, "source", "R1.3", /pojedynczy bit.*R1\./],
    [ton, "preset_ms", "0", /od 1 ms/],
    [ton, "timer_index", "T2", /T2 jest już zajęty: Main, Network 1/],
    [ton, "timer_index", "T4", /poza zakresem 0–3/],
    [ton, "timer_index", "C1", /Podaj numer/],
  ])("refuses %#", (el, key, text, reason) => {
    expect(write(el, key, text)).toMatch(reason);
  });

  it("names every refused field of the dialog and keeps the good ones", () => {
    const { element, errors } = writeFields(ton, { preset_ms: "x", done_address: "Q5", timer_index: "T1" }, ctx);
    expect(Object.keys(errors)).toEqual(["preset_ms"]);
    expect(element).toMatchObject({ preset_ms: 1000, timer_index: 1, done_address: { area: "coil", index: 5 } });
  });

  it("reads and writes times the way people type them", () => {
    expect(["1500", "1500 ms", "1.5s", "1,5 s", "T#2s", "1m30s", "1h"].map(parseTime)).toEqual([
      1500, 1500, 1500, 1500, 2000, 90_000, 3_600_000,
    ]);
    expect(["", "s", "-5", "2x"].map(parseTime)).toEqual([null, null, null, null]);
    expect([500, 1500, 90_000, 60_000].map(timeText)).toEqual(["500 ms", "1.5 s", "1 min 30 s", "1 min"]);
  });
});

describe("changing the type", () => {
  it("keeps the address, the time and the number", () => {
    expect(convertElement(contact, "contact_nc")).toEqual({ ...contact, type: "contact_nc" });
    expect(convertElement(ton, "rto")).toEqual({ ...ton, type: "rto", reset_address: null });
  });
  it("keeps the second input of a counter and refuses another family", () => {
    const reset = { area: "discrete", index: 3 } as const;
    const ctu: LadderElement = { type: "ctu", id: "k", preset: 5, counter_index: 1, done_address: null, reset_address: reset };
    const ctd = convertElement(ctu, "ctd");
    expect(ctd).toEqual({ type: "ctd", id: "k", preset: 5, counter_index: 1, done_address: null, load_address: reset });
    expect(convertElement(ctd, "ctu")).toEqual(ctu);
    expect(convertElement(contact, "coil")).toBe(contact);
  });
});

describe("tag suggestions", () => {
  it("offers bits for contacts and words for blocks, best match first", () => {
    const names = (q: string, kind: "bit" | "word") => suggestAddresses(q, symbols, kind).map((s) => s.name);
    expect(names("", "bit")).toEqual(["Motor_Run", "Stop"]);
    expect(names("", "word")).toEqual(["Setpoint"]);
    expect(names("st", "bit")).toEqual(["Stop"]);
    expect(names("silnik", "bit")).toEqual(["Motor_Run"]);
    expect(names("i1", "bit")).toEqual(["Stop"]);
  });
});

describe("a tag named together with its address", () => {
  const start = { id: "s", name: "Start", area: "discrete" as const, index: 1, data_type: "bool" as const, comment: "", address_display: "I1" };
  const at = { ...ctx, symbols: [start] };
  const contact = { type: "contact_no", id: "c", address: { area: "discrete", index: 0 } } as LadderElement;
  const write = (raw: string) => writeField(contact, "address", raw, at);

  it("takes the address and reports the new tag", () => {
    expect(write("i5 Pompa")).toEqual({
      ok: true,
      element: { ...contact, address: { area: "discrete", index: 5 } },
      tag: { address: { area: "discrete", index: 5 }, name: "Pompa" },
    });
  });

  it("asks for no tag that is already there", () => {
    expect(write("I1 start")).toMatchObject({ ok: true, tag: undefined });
  });

  it.each([
    ["I1 Pompa", "ma już tag „Start”"],
    ["I5 Start", "już jest, pod adresem I1"],
    ["I5 M3", "nie wygląda jak adres"],
    ["I5 2x", "zaczyna się od litery"],
    ["I5 Start_Pompa", "najwyżej 10"],
    ["R5.3 Bit", "jeden bit rejestru"],
    ["T1 Czas", "należy do timera"],
  ])("refuses %s", (raw, why) => {
    const r = write(raw);
    expect(r.ok ? "" : r.error).toContain(why);
  });

  it("knows a tag from an earlier field of the same dialog", () => {
    const math = { type: "move", id: "m", source: { area: "holding", index: 0 }, dest: { area: "holding", index: 1 } } as LadderElement;
    const both = writeFields(math, { source: "R5 Poziom", dest: "R6 Poziom" }, at);
    expect(both.tags.map((t) => t.name)).toEqual(["Poziom"]);
    expect(both.errors.dest).toContain("już jest");
    expect(writeFields(math, { source: "R5 Poziom", dest: "Poziom" }, at).errors).toEqual({});
  });
});
