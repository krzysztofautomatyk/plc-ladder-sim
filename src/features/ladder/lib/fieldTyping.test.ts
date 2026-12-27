import { describe, expect, it } from "vitest";
import type { MemoryConfig, PlcSymbol } from "../../../shared/lib/types";
import type { TypingRule } from "../../../shared/lib/typingRules";
import { parseTime, resolveAddress, type FieldKind } from "./elementFields";
import { addressRule, fieldRule } from "./fieldTyping";

const memory: MemoryConfig = {
  inputs: 128, outputs: 16, markers: 16, data16: 1024, data32: 0, internal16: 10, timers: 64, counters: 4,
};
const tag = (name: string, area: PlcSymbol["area"], index: number, comment = ""): PlcSymbol => ({
  id: name, name, area, index, comment, data_type: "bool", address_display: "",
});
const symbols = [tag("Motor_Run", "coil", 0, "Silnik pompy"), tag("Setpoint", "holding", 40), tag("Tag 05", "discrete", 3)];

function typed(rule: TypingRule, keys: string): string {
  let text = "";
  for (const key of keys) {
    const start = /\d/.test(key) && rule.zero?.test(text) ? text.replace(/0+$/, "") : text;
    if (rule.accepts(start + key, start + key)) text = start + key;
  }
  return text;
}
const type = (kind: FieldKind, keys: string) => typed(fieldRule(kind, symbols, memory), keys);

describe("typing into a field of an instruction", () => {
  it.each<[FieldKind, string, string]>([
    // Everything that is good can be typed key by key.
    ["time", "1500", "1500"],
    ["time", "1500 ms", "1500 ms"],
    ["time", "1.5s", "1.5s"],
    ["time", "2,5 min", "2,5 min"],
    ["time", "T#2s", "T#2s"],
    ["time", "1h 30m 5s", "1h 30m 5s"],
    ["time", "4294967295", "4294967295"],
    ["count", "65535", "65535"],
    ["timer", "T63", "T63"],
    ["timer", "t5", "t5"],
    ["timer", "12", "12"],
    ["counter", "C3", "C3"],
    ["bit", "I127", "I127"],
    // An address with the name of a new tag.
    ["bit", "I5 Start_1", "I5 Start_1"],
    ["bit", "I5  Start", "I5 Start"],
    ["bit", "I5 1Start", "I5 Start"],
    ["bit", "I5 Start_Pompa", "I5 Start_Pomp"],
    ["word", "R5 Poziom", "R5 Poziom"],
    ["word", "T1 Czas", "T1"],
    ["bit", "I999 Start", "I99 Start"],
    ["bit", "Q0 Mx", "Q0 M"],
    ["bit", "%Q15", "%Q15"],
    ["bit", "R10.15", "R10.15"],
    ["bit", "MR9.0", "MR9.0"],
    ["bit", "T255", "T255"],
    ["bit", "R3583", "R3583"],
    ["bit", "motor_run", "motor_run"],
    ["bit", "Tag 05", "Tag 05"],
    ["bit", "pompy", "pompy"],
    ["word", "Setpoint", "Setpoint"],
    ["word", "TV12", "TV12"],
    ["word", "IW1023", "IW1023"],
    ["word", "MW7", "MW7"],
    // What cannot be right stops at once.
    ["time", "abc", ""],
    ["time", "12x3y", "123"],
    ["time", "-5", "5"],
    ["time", "42949672950", "4294967295"],
    ["count", "ten", ""],
    ["count", "65536", "6553"],
    ["count", "0", ""],
    ["timer", "T64", "T6"],
    ["timer", "C1", "1"],
    ["timer", "Txyz", "T"],
    ["counter", "C4", "C"],
    ["bit", "I128", "I12"],
    ["bit", "I0.5", "I5"],
    ["bit", "R10.16", "R10.1"],
    ["bit", "R2000", "R200"],
    ["bit", "xzx", ""],
    ["word", "R10.3", "R103"],
    ["word", "MR10", "MR1"],
    ["word", "IW1024", "IW102"],
  ])("%s: %s gives %s", (kind, keys, result) => {
    expect(type(kind, keys)).toBe(result);
  });

  it("lets a wrong beginning be mended", () => {
    const rule = fieldRule("bit", symbols, memory);
    // "10.3" is left of R10.3; typing "MR" in front goes through "M10.3".
    expect(rule.accepts("M10.3", "M")).toBe(true);
    expect(rule.accepts("x10.3", "x")).toBe(false);
  });

  it("has a way to type every address in the allocation", () => {
    const bit = fieldRule("bit", symbols, memory);
    for (const [prefix, size] of [["I", 128], ["Q", 16], ["M", 16], ["MR", 10], ["R", 1024], ["IW", 1024]] as const) {
      for (let i = 0; i < size; i++) {
        const text = `${prefix}${i}`;
        expect(typed(bit, text)).toBe(text);
        expect(resolveAddress(text, [])).not.toBeNull();
      }
    }
  });

  it("offers nothing in an area without memory", () => {
    expect(typed(addressRule("any", [], { ...memory, inputs: 0 }), "I0")).toBe("I");
  });

  it("accepts a time only when it can be read or finished", () => {
    for (const text of ["1", "1.5s", "3 min 2 s", "t#10ms"]) expect(parseTime(text)).not.toBeNull();
    const { accepts } = fieldRule("time", [], memory);
    for (const text of ["s", "1..5", "1x", "1 s s", "5e3", "0x10"]) expect(accepts(text, text)).toBe(false);
  });
});
