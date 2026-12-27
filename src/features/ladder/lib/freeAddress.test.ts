import { describe, expect, it } from "vitest";
import type { MemoryConfig, PlcProgramUnit, PlcSymbol } from "../../../shared/lib/types";
import { freeAddress, freePrefixes, takenIndexes } from "./freeAddress";

const memory = { data32: 0, inputs: 8, outputs: 2, markers: 8, data16: 8, internal16: 8, timers: 8, counters: 8 } as MemoryConfig;
const unit = (...indexes: number[]): PlcProgramUnit =>
  ({
    id: "p", name: "P", kind: "program", description: "", calls: [],
    program: {
      name: "P", version: "1", description: "", metadata: {},
      rungs: [{
        id: "r", comment: "", enabled: true, or_branches: [],
        elements: indexes.map((index) => ({ type: "coil", id: `q${index}`, address: { area: "coil", index } })),
      }],
    },
  }) as unknown as PlcProgramUnit;
const tag = (area: PlcSymbol["area"], index: number) => ({ id: `${area}${index}`, name: "x", area, index }) as PlcSymbol;

describe("the first free address", () => {
  it("skips what the program or a tag uses", () => {
    const taken = takenIndexes([unit(0)], [tag("memory_bit", 0), tag("memory_bit", 1)]);
    expect(freeAddress("Q", taken, memory)).toBe("Q1");
    expect(freeAddress("M", taken, memory)).toBe("M2");
    expect(freeAddress("R", taken, memory)).toBe("R0");
  });

  it("is nothing when the area is full", () => {
    expect(freeAddress("Q", takenIndexes([unit(0, 1)], []), memory)).toBeNull();
  });

  it("is offered for a bare prefix of the right kind", () => {
    expect(freePrefixes("m", "bit", ["Q"])).toEqual(["M"]);
    expect(freePrefixes("", "bit", ["Q", "M"])).toEqual(["Q", "M"]);
    expect(freePrefixes("M1", "bit", ["Q"])).toEqual([]);
    expect(freePrefixes("MR", "bit", [])).toEqual([]);
    expect(freePrefixes("mr", "word", [])).toEqual(["MR"]);
  });
});
