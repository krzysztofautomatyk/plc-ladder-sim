import { afterEach, describe, expect, it } from "vitest";
import type { LadderElement, MemoryConfig, MemorySnapshot, NumType } from "../types";
import { setNotation } from "./address/addressFormat";
import { writesOf } from "./address/addressMap";
import { convertElement, fieldText, writeField, writeFields, type FieldContext } from "./elementFields";
import { numberPossible, numberText, parseNumber, readNumber } from "./numberTypes";
import { simulationFields } from "./simulation";

const memory: MemoryConfig = {
  inputs: 16, outputs: 16, markers: 16, data16: 100, data32: 0, internal16: 100, timers: 4, counters: 4,
};
const ctx: FieldContext = { symbols: [], memory, instanceOwner: () => null };
const math = (data_type: NumType): LadderElement => ({
  type: "math", id: "m", op: "add", data_type,
  a: { area: "holding", index: 0 }, b: { area: "holding", index: 2 }, dest: { area: "holding", index: 4 },
});
const typed = (type: NumType, key: string, text: string) => {
  const r = writeField(math(type), key, text, ctx);
  return r.ok ? fieldText(r.element, key) : `! ${r.error}`;
};

afterEach(() => setNotation("plc_sim"));

describe("numbers of a box with a type", () => {
  it("codes constants as the backend does", () => {
    // The same table is in `compiler/tests/operands.rs`: 3.5 is 0x40600000.
    expect(parseNumber("real", "3.5")).toEqual({ area: "constant", index: 0, high: 0x4060 });
    expect(parseNumber("int", "-100")).toEqual({ area: "constant", index: 65436 });
    expect(parseNumber("d_int", "-2")).toEqual({ area: "constant", index: 0xfffe, high: 0xffff });
    expect(parseNumber("d_int", "16#12345678")).toEqual({ area: "constant", index: 0x5678, high: 0x1234 });
  });

  it.each<[NumType, string, string]>([
    ["word", "65535", "65535"],
    ["int", "-32768", "-32768"],
    ["d_int", "2147483647", "2147483647"],
    ["real", "0,1", "0.1"],
    ["real", "-1e6", "-1000000"],
    ["real", "3", "3"],
  ])("%s takes %s back as %s", (type, text, shown) => {
    expect(typed(type, "a", text)).toBe(shown);
  });

  it.each<[NumType, string, string, RegExp]>([
    ["word", "a", "-1", /nie mieści się w typie WORD/],
    ["int", "a", "40000", /nie mieści się w typie INT/],
    ["int", "a", "1.5", /nie mieści się w typie INT/],
    ["real", "dest", "3.5", /Nie ma takiego adresu/],
    ["real", "dest", "R99", /dwa rejestry.*R100/],
    ["d_int", "a", "TV0", /timera albo licznika/],
  ])("%s refuses %s = %s", (type, key, text, reason) => {
    expect(typed(type, key, text)).toMatch(reason);
  });

  it("lets a number be typed sign by sign", () => {
    for (const text of ["-", "-3", "-3.", "-3.5", "1e", "1e-", "1e-3"]) expect(numberPossible("real", text), text).toBe(true);
    expect(numberPossible("int", "-")).toBe(true);
    expect(numberPossible("word", "-")).toBe(false);
    expect(numberPossible("int", "3.")).toBe(false);
  });

  it("reads the same texts again after another type is chosen", () => {
    const texts = { a: "100", b: "R2", dest: "R4" };
    const real = writeFields(math("real"), texts, ctx);
    expect(real.errors).toEqual({});
    expect(fieldText(real.element, "a")).toBe("100");
    expect(writeFields(math("int"), { ...texts, a: "1.5" }, ctx).errors.a).toMatch(/INT/);
  });

  it("puts the upper word first", () => {
    const words = Array<number>(100).fill(0);
    [words[0], words[1], words[2]] = [0x4060, 0, 0xffff];
    const live = { holding_registers: words } as unknown as MemorySnapshot;
    const at = (index: number) => ({ area: "holding" as const, index });
    expect(readNumber(live, at(0), "real")).toBe(3.5);
    expect(readNumber(live, at(2), "int")).toBe(-1);
    expect(numberText("real", Math.fround(0.1))).toBe("0.1");
  });

  it("knows both registers of a result, also when they are forced", () => {
    expect(writesOf(math("real")).map((a) => a.index)).toEqual([4, 5]);
    expect(writesOf(math("int")).map((a) => a.index)).toEqual([4]);
    expect(simulationFields(math("real")).map((f) => f.address.index)).toEqual([0, 1, 2, 3, 4, 5]);
  });

  it("names a pair of words as Siemens does", () => {
    setNotation("siemens");
    expect(typed("real", "dest", "%MD20")).toBe("%MD20");
    expect(typed("d_int", "a", "DB1.DBD4")).toBe("%DB1.DBD4");
    expect(typed("int", "a", "%MW20")).toBe("%MW20");
    expect(typed("int", "a", "%MD20")).toMatch(/^!/);
  });
});

describe("the up and down counter", () => {
  const ctud: LadderElement = {
    type: "ctud", id: "c", preset: 5, counter_index: 1, down_address: { area: "discrete", index: 1 },
    reset_address: { area: "discrete", index: 2 }, load_address: { area: "discrete", index: 3 },
    done_address: { area: "coil", index: 0 }, zero_address: { area: "coil", index: 1 },
  };

  it("keeps the inputs that the other counter has too", () => {
    expect(convertElement(ctud, "ctu")).toMatchObject({ reset_address: ctud.type === "ctud" && ctud.reset_address });
    expect(convertElement(ctud, "ctd")).toMatchObject({ load_address: { area: "discrete", index: 3 } });
  });

  it("writes both outputs", () => {
    expect(writesOf(ctud).map((a) => a.index)).toEqual([0, 1]);
  });
});
