import { describe, expect, it } from "vitest";
import { typeAt, writings } from "./literal";
import type { Scope } from "./operands";

const texts = (text: string, type?: string) => writings(text, type).map((w) => w.text);

describe("a constant written another way", () => {
  it("keeps its value in every format", () => {
    expect(writings("16#047E", "Word")).toEqual([
      { format: "dec", text: "1150", now: false },
      { format: "hex", text: "16#047E", now: true },
      { format: "bin", text: "2#0000_0100_0111_1110", now: false },
    ]);
    expect(texts("1150", "Word")[1]).toBe("16#047E");
    expect(texts("2#0000_0100_0111_1110")[0]).toBe("1150");
    expect(texts("8#17", "Byte")).toEqual(["15", "16#0F", "2#0000_1111"]);
  });
  it("has the bits of a signed number", () => {
    expect(texts("-1", "Int")[1]).toBe("16#FFFF");
    expect(texts("16#FFFF", "Int")[0]).toBe("-1");
    expect(texts("16#FFFF", "DInt")[0]).toBe("65535");
    expect(texts("-1")[1]).toBe("16#FFFF");
  });
  it("keeps the type that is written before it", () => {
    expect(texts("DWORD#16#0A", "Word")).toEqual(["DWORD#10", "DWORD#16#0A", "DWORD#2#0000_0000_0000_0000_0000_0000_0000_1010"]);
    expect(texts("W#16#000A")).toEqual(["10", "W#16#000A", "2#0000_0000_0000_1010"]);
  });
  it("leaves alone what is no whole number or does not fit", () => {
    for (const text of ["#control", '"Tag"', "T#2s", "1.5", "TRUE", "%MW10", ""]) expect(texts(text)).toEqual([]);
    expect(texts("5", "Real")).toEqual([]);
    expect(texts("70000", "Word")).toEqual([]);
    expect(texts("-1", "Word")).toEqual([]);
  });
  it("takes the type of a MOVE from its output", () => {
    const scope: Scope = { local: [{ name: "wide", type: "DWord" }], tags: [], data: [], inside: () => undefined } as Scope;
    expect(typeAt({ id: 1, name: "Move", reads: { in: "16#1" }, writes: { out1: ["#wide"] } }, "in", scope)).toBe("DWord");
  });
});
