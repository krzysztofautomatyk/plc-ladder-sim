import { describe, expect, it } from "vitest";
import { alarmBit, operandOf } from "./hmi";
import {
  channelOf,
  channelRows,
  ioList,
  moduleOf,
  ioModules,
  parseAddress,
  withAddress,
} from "./hardware/io";
import { deviceFacts } from "./hardware/hardware";
import { inLanguage } from "./texts";
import { readable, sameSettings } from "./blocks/parameters";
import { leftText, progressOf } from "../tia/tiaProgress";
import type { MirrorItem } from "../../shared/types/mirror";

describe("tags of a panel", () => {
  it("are written as the program writes them", () => {
    expect(operandOf("Dane.Silnik.Praca")).toBe('"Dane".Silnik.Praca');
    expect(operandOf('"Dane 1"."Alarm 2"[3].x')).toBe('"Dane 1"."Alarm 2"[3].x');
    expect(operandOf("Start")).toBe('"Start"');
    expect(operandOf("")).toBe("");
  });
  it("lead from an alarm to its bit", () => {
    expect(alarmBit("Alarmy.Slowo", "3")).toBe('"Alarmy".Slowo.%X3');
    expect(alarmBit("Alarmy.Slowo", "")).toBe('"Alarmy".Slowo');
  });
});

describe("inputs and outputs", () => {
  const module = (name: string, position: number, io: string, start: number, bits: number) => ({
    name,
    type: "",
    position,
    class: "None",
    builtIn: false,
    addresses: [{ io, start, bits }],
  });
  const station = deviceFacts({
    name: "AS1",
    type: "",
    group: "",
    comment: "",
    items: [module("DI", 1, "Input", 10, 16), module("AI", 2, "Input", 20, 64), module("DQ", 3, "Output", 10, 8)],
  });
  const modules = ioModules([station]);
  it("know their module and channel", () => {
    const at = (text: string) => {
      const address = parseAddress(text)!;
      const m = moduleOf(address, modules);
      return m && [m.item.name, channelOf(address, m)];
    };
    expect(at("%I11.2")).toEqual(["DI", 10]);
    expect(at("%IW22")).toEqual(["AI", 1]);
    expect(at("%Q10.7")).toEqual(["DQ", 7]);
    expect(at("%I12.0")).toBeNull();
    expect(at("%M10.0")).toBeNull();
    expect(parseAddress("%I11")).toBeNull();
  });
  it("are listed by their addresses", () => {
    const tag = (name: string, address: string) => ({ name, address, type: "Bool", comment: "" });
    const table = { id: 7, body: { tags: [tag("c", "%Q10.0"), tag("b", "%I12.0"), tag("a", "%I10.1"), tag("m", "%M1.0")] } };
    const rows = ioList([table as unknown as MirrorItem], [station]);
    expect(rows.map((r) => [r.tag, r.module?.item.name ?? null, r.channel])).toEqual([
      ["a", "DI", 1],
      ["b", null, null],
      ["c", "DQ", 0],
    ]);
  });
  it("stand in their module, also the free ones", () => {
    const tag = { name: "a", address: "%Q10.1", type: "Bool", comment: "" };
    const io = ioList([{ id: 7, body: { tags: [tag] } } as unknown as MirrorItem], [station]);
    const rows = channelRows(io[0]!.module!.item, io);
    expect(rows.map((r) => r.address)).toEqual([0, 1, 2, 3, 4, 5, 6, 7].map((n) => `%Q10.${n}`));
    expect(rows[1]!.tags.map((t) => t.tag)).toEqual(["a"]);
    const analog = channelRows({ ...station.device.items[1]!, typeName: "AI 4xU/I ST" }, []);
    expect(analog.map((r) => r.address)).toEqual(["%IW20", "%IW22", "%IW24", "%IW26"]);
  });
  it("show their address beside a tag, and only there", () => {
    const address = (name: string) => (name === "Start" ? "%I1.0" : undefined);
    expect(withAddress('"Start"', address)).toBe('%I1.0 "Start"');
    expect(withAddress('"Start", "Inny"', address)).toBe('%I1.0 "Start", "Inny"');
    expect(withAddress('"Start".Praca', address)).toBe('"Start".Praca');
    expect(withAddress('"DB".x["Start"]', address)).toBe('"DB".x["Start"]');
  });
});

describe("texts and parameters", () => {
  it("come in the chosen language, or in the first one", () => {
    const text = "\u0001en-GB\u0002Pump\u0001sv-SE\u0002Pumpen";
    expect(inLanguage(text, "sv-SE")).toBe("Pumpen");
    expect(inLanguage(text, "pl-PL")).toBe("Pump");
    expect(inLanguage("Pump", "sv-SE")).toBe("Pump");
    expect(inLanguage(undefined, "sv-SE")).toBe("");
  });
  it("are named and without what says nothing", () => {
    const found = readable({ InputDelay: "6", TypeGuid: "x", DiagnosticsShortCircuitToGround: "True", Empty: "" });
    expect(found.map((p) => p.value).sort()).toEqual(["3,2 ms", "tak"]);
    expect(found.find((p) => p.key === "InputDelay")!.name).toContain("Filtr");
    // A value that nobody knows is told as it is.
    expect(readable({ InputDelay: "99" })[0]!.value).toBe("99");
    const one = { io: "Input", params: found };
    const rows = sameSettings([{ ...one, number: 0 }, { ...one, number: 1 }, { ...one, number: 5 }, { ...one, io: "Output", number: 2 }]);
    expect(rows.map((r) => r.channels)).toEqual(["0–1, 5", "2"]);
  });
});

describe("the progress of a reading", () => {
  it("tells the time that is left once it can know it", () => {
    let p = progressOf(null, "progress 1/100 device A", 0);
    expect(p).toMatchObject({ kind: "device", at: 1, of: 100, name: "A", left: null });
    p = progressOf(p, "progress 11/100 device B", 20_000);
    expect(p!.left).toBe(180_000);
    // Another part of the work has its own speed.
    p = progressOf(p, "progress 1/900 export Main", 30_000);
    expect(p!.left).toBeNull();
    expect(progressOf(p, "keep", 40_000)).toBeNull();
    expect(leftText(180_000)).toBe("około 3 min");
    expect(leftText(20_000)).toBe("mniej niż minuta");
  });
});
