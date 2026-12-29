import { describe, expect, it } from "vitest";
import { formatted, hasFormats, typedValue } from "./valueFormat";

describe("a value in the chosen format", () => {
  it("has the width of its type", () => {
    expect(formatted("10", "Int", "hex")).toBe("16#000A");
    expect(formatted("10", "USInt", "bin")).toBe("2#0000_1010");
    expect(formatted("16#00FF", "Word", "dec")).toBe("255");
    expect(formatted("16#00FF", "Word", "bin")).toBe("2#0000_0000_1111_1111");
    expect(formatted("18446744073709551615", "ULInt", "hex")).toBe("16#FFFFFFFFFFFFFFFF");
  });
  it("shows a negative number with its bits", () => {
    expect(formatted("-1", "Int", "hex")).toBe("16#FFFF");
    expect(formatted("-2", "SInt", "bin")).toBe("2#1111_1110");
    expect(formatted("-2147483648", "DINT", "hex")).toBe("16#80000000");
  });
  it("leaves the rest as it is", () => {
    expect(formatted("TRUE", "Bool", "hex")).toBe("TRUE");
    expect(formatted("1.5", "Real", "bin")).toBe("1.5");
    expect(formatted("T#5s", "Time", "hex")).toBe("T#5s");
    expect(formatted("16#0F", "Byte")).toBe("16#0F");
    expect([hasFormats("Word"), hasFormats("Real"), hasFormats("Bool")]).toEqual([true, false, false]);
  });
});

describe("a typed value", () => {
  it("is read in the format that is shown", () => {
    expect(typedValue("FF", "Word", "hex")).toBe("255");
    expect(typedValue("101", "Int", "bin")).toBe("5");
    expect(typedValue("101", "Int", "dec")).toBe("101");
    expect(typedValue("2#1111_0000", "Byte")).toBe("240");
  });
  it("gives the sign back", () => {
    for (const format of ["dec", "hex", "bin"] as const)
      for (const n of ["-1", "-32768", "32767"]) expect(typedValue(formatted(n, "Int", format), "Int", format)).toBe(n);
  });
  it("does not hide what cannot be a value", () => {
    expect(typedValue("102", "Int", "bin")).toBe("102");
    expect(typedValue("70000", "Int")).toBe("70000");
    expect(typedValue("16#1FFFF", "Int")).toBe("131071");
    expect(typedValue("abc", "Int")).toBe("abc");
  });
});
