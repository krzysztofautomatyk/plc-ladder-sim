import { afterEach, describe, expect, it } from "vitest";
import { parseNumber } from "../numberTypes";
import { formatAddress, parseVarString, setNotation } from "./addressFormat";
import { newTagError, writeField, type FieldContext } from "../elementFields";
import { addressRule } from "../fieldTyping";
import { freeAddress, takenIndexes } from "./freeAddress";
import { formatSiemens, parseSiemens, siemensPossible } from "./siemensAddress";
import { SIEMENS_MEMORY_CONFIG } from "../../project/watchTables";
import type { Address, LadderElement, PlcSymbol } from "../../types";

const memory = SIEMENS_MEMORY_CONFIG;
const context: FieldContext = { symbols: [], memory, instanceOwner: () => null };

/** The same table is in `src-tauri/src/plc/siemens.rs`. */
const TABLE: [string, Address][] = [
  ["%I0.0", { area: "discrete", index: 0 }],
  ["%I1.7", { area: "discrete", index: 15 }],
  ["%Q0.3", { area: "coil", index: 3 }],
  ["%M10.5", { area: "memory_bit", index: 85 }],
  ["%IW64", { area: "input_reg", index: 32 }],
  ["%MW10", { area: "memory_word", index: 5 }],
  ["%MW10.X3", { area: "memory_word", index: 5, bit: 3 }],
  ["%QW64", { area: "memory_word", index: 2080 }],
  ["%DB1.DBW4", { area: "holding", index: 2 }],
  ["%DB1.DBX4.0", { area: "holding", index: 2, bit: 8 }],
  ["%DB1.DBX5.0", { area: "holding", index: 2, bit: 0 }],
  ["IEC_Timer_3_DB.Q", { area: "holding", index: 2055 }],
  ["IEC_Timer_3_DB.ET", { area: "holding", index: 2054 }],
  ["IEC_Counter_0_DB.QU", { area: "holding", index: 3073 }],
  ["IEC_Counter_0_DB.CV", { area: "holding", index: 3072 }],
];

afterEach(() => setNotation("plc_sim"));

describe("addresses of Siemens", () => {
  it("reads back every form as written, and can be typed letter by letter", () => {
    for (const [text, address] of TABLE) {
      expect(parseSiemens(text), text).toEqual(address);
      expect(formatSiemens(address)).toBe(text);
      const kind = address.bit != null || /\.(\d|Q|QU)$/.test(text) ? "bit" : "word";
      for (let i = 1; i <= text.length; i++) {
        expect(siemensPossible(text.slice(0, i), kind), text.slice(0, i)).toBe(true);
      }
    }
  });

  it("refuses what an S7 does not have", () => {
    for (const text of ["I0", "%I0.8", "%M512.0", "%MW11", "%MW4096", "%DB2.DBW0", "%DB1.DBW1", "T0.CV", "C0.ET", ""]) {
      expect(parseSiemens(text), text).toBeNull();
    }
    expect(siemensPossible("%I0.8", "bit")).toBe(false);
    expect(siemensPossible("%M600", "bit")).toBe(false);
  });

  it("takes the short names of timers and counters", () => {
    expect(formatSiemens(parseSiemens("T3")!)).toBe("IEC_Timer_3_DB.Q");
    expect(formatSiemens(parseSiemens("C1.CV")!)).toBe("IEC_Counter_1_DB.CV");
  });

  it("follows the open project", () => {
    const address: Address = { area: "discrete", index: 9 };
    expect([formatAddress(address), parseVarString("%I1.1")]).toEqual(["I9", null]);
    setNotation("siemens");
    expect(formatAddress(address)).toBe("%I1.1");
    expect(parseVarString("I1.1")?.address).toEqual(address);
    expect(parseVarString("I9")).toBeNull();
  });
});

describe("typing in a project for Siemens", () => {
  const move = { type: "move", id: "m", source: { area: "holding", index: 0 }, dest: { area: "holding", index: 1 } } as LadderElement;

  it("a box reads a constant, but nothing writes to one", () => {
    setNotation("siemens");
    const good = writeField(move, "source", "100", context);
    expect(good.ok && (good.element as { source: Address }).source).toEqual({ area: "constant", index: 100 });
    expect(writeField(move, "dest", "100", context).ok).toBe(false);
    expect(parseNumber("word", "16#FF")).toEqual({ area: "constant", index: 255 });
    expect(parseNumber("word", "70000")).toBeNull();
    expect(addressRule("word", [], memory, true, "word").accepts("100", "100")).toBe(true);
  });

  it("names a tag on the way, also a member of a data block", () => {
    setNotation("siemens");
    const made = writeField(move, "dest", "%MW20 Motor.Predkosc_zadana", context);
    expect(made.ok && made.tag?.name).toBe("Motor.Predkosc_zadana");
    expect(newTagError({ address: { area: "memory_word", index: 10 }, name: "Motor..x" }, [])).toBeTruthy();
    setNotation("plc_sim");
    expect(newTagError({ address: { area: "memory_word", index: 10 }, name: "a.b" }, [])).toBeTruthy();
  });

  it("a free word does not lie on used bits", () => {
    setNotation("siemens");
    const tag = (area: PlcSymbol["area"], index: number): PlcSymbol => ({
      id: `${area}${index}`, name: "x", area, index, data_type: "bool", comment: "", address_display: "",
    });
    const taken = takenIndexes([], [tag("memory_bit", 3), tag("memory_word", 1)]);
    expect(freeAddress("MR", taken, memory)).toBe("%MW4");
    expect(freeAddress("M", taken, memory)).toBe("%M0.0");
  });
});
