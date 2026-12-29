import { describe, expect, it } from "vitest";
import { cpuTags } from "./io";
import type { MirrorHardware, MirrorItem } from "../../../shared/types/mirror";

const tag = (name: string, address: string, type = "Bool") => ({ name, address, type, comment: "" });
const table = (id: number, name: string, tags: ReturnType<typeof tag>[]): MirrorItem => ({
  id,
  name,
  kind: "tags",
  group: "",
  number: 0,
  body: { title: "", comment: "", facts: {}, sections: [], networks: [], tags },
});
const cpu = (params: Record<string, string>): MirrorHardware => ({ name: "PLC", type: "", position: 1, class: "CPU", builtIn: false, params });
const tables = [
  table(1, "General", [tag("First", "%M1.0"), tag("Fast", "%M0.0"), tag("Clock", "%MB0", "Byte"), tag("Else", "%M10.0")]),
  table(2, "More", [tag("Word", "%MW0", "Word"), tag("Input", "%I0.0")]),
];

describe("tags of a CPU", () => {
  it("are those in its clock byte and system byte, in the order of their addresses", () => {
    const own = cpuTags(cpu({ ClockMemoryByte: "True", ClockMemoryByteAddress: "0", SystemMemoryByte: "True", SystemMemoryByteAddress: "1" }), tables);
    expect(own.map((t) => [t.tag.name, t.table])).toEqual([["Clock", "General"], ["Fast", "General"], ["First", "General"]]);
  });

  it("are none while the bytes are switched off", () => {
    expect(cpuTags(cpu({ ClockMemoryByte: "False", ClockMemoryByteAddress: "0" }), tables)).toEqual([]);
    expect(cpuTags(cpu({}), tables)).toEqual([]);
  });
});
