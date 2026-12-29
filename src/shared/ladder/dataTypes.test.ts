import { describe, expect, it } from "vitest";
import { DECLARED, hasStart, startOfType, typeOf } from "./dataTypes";

const value = (text: string, type: string) => {
  const result = startOfType(text, type);
  return "value" in result ? result.value : null;
};

describe("types", () => {
  it("are written as in TIA Portal", () => {
    for (const type of DECLARED().flatMap((g) => g.types)) expect(typeOf(type.toUpperCase())).toBe(type);
    expect(typeOf("tod")).toBe("Time_Of_Day");
    expect(typeOf("string [ 20 ]")).toBe("String[20]");
    expect(typeOf("array[0..9] of real")).toBe("Array[0..9] of Real");
    expect(typeOf("ARRAY [1..3,-1..1] OF string[8]")).toBe("Array[1..3, -1..1] of String[8]");
    expect(typeOf('"Silnik_typ"')).toBe('"Silnik_typ"');
    expect(typeOf('Array[0..3] of "Silnik_typ"')).toBe('Array[0..3] of "Silnik_typ"');
  });

  it("that do not exist are refused", () => {
    for (const text of ["", "Float", "String[0]", "String[255]", "Array[9..0] of Int", "Array[0..9] of", "Array[0..1] of Array[0..1] of Int", '"a<b"', "Struct"]) {
      expect(typeOf(text), text).toBeNull();
    }
  });
});

describe("start values", () => {
  it("get the form of TIA Portal", () => {
    const cases: [string, string, string][] = [
      ["1,5", "Real", "1.5"],
      ["5", "Real", "5.0"],
      ["1e3", "LReal", "1e3"],
      ["-100000", "DInt", "-100000"],
      ["9223372036854775807", "LInt", "9223372036854775807"],
      ["255", "Byte", "16#FF"],
      ["2#1010", "Byte", "16#A"],
      ["16#ff", "DInt", "16#FF"],
      ["1m30s", "Time", "T#1m30s"],
      ["t#-5S", "Time", "T#-5s"],
      ["5s", "S5Time", "S5T#5s"],
      ["2028-02-29", "Date", "D#2028-02-29"],
      ["12:30:00", "Time_Of_Day", "TOD#12:30:00"],
      ["DTL#2026-12-28-12:30:00.5", "DTL", "DTL#2026-12-28-12:30:00.5"],
      ["Pompa", "String", "'Pompa'"],
      ["Żuraw", "WString[10]", "WSTRING#'Żuraw'"],
      ["WCHAR#'Ż'", "WChar", "WCHAR#'Ż'"],
      ["it$'s", "String", "'it$'s'"],
      ["1", "Bool", "TRUE"],
      ["  ", "Real", ""],
    ];
    for (const [text, type, expected] of cases) expect(value(text, type), `${type} ${text}`).toBe(expected);
  });

  it("that do not fit the type are refused", () => {
    const cases: [string, string][] = [
      ["256", "Byte"], ["-129", "SInt"], ["2147483648", "DInt"], ["1.5", "DInt"], ["4e38", "Real"], ["abc", "Real"],
      ["T#", "Time"], ["5", "Time"], ["2026-02-30", "Date"], ["25:00:00", "Time_Of_Day"], ["2026-12-28", "DTL"],
      ["Żuraw", "String"], ["AB", "Char"], ["it's", "String"], ["123456", "String[5]"], ["1", "Array[0..1] of Int"],
    ];
    for (const [text, type] of cases) expect(value(text, type), `${type} ${text}`).toBeNull();
  });

  it("of arrays and timers are set in TIA Portal", () => {
    expect([hasStart("Array[0..1] of Int"), hasStart("IEC_TIMER"), hasStart('"Typ"')]).toEqual([false, false, false]);
    expect([hasStart("String[8]"), hasStart("DTL"), hasStart("Real")]).toEqual([true, true, true]);
  });
});
