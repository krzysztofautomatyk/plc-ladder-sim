import { describe, expect, it } from "vitest";
import type { S7Effects, S7Reading, S7Signal } from "../../shared/types/s7";
import { boxOf, bytesOf, parseHmi, readSceneFile, sceneFile, symbolsOf } from "./hmi";
import {
  byDevice,
  confirmation,
  dropped,
  fitting,
  judged,
  linked,
  matching,
  ofDriveSignal,
  rooms,
  spotsOf,
  stemOf,
  sureOf,
  unusual,
  zonesOf,
} from "./signals";
import type { Hmi, HmiItem } from "./types";

const signal = (name: string, more: Partial<S7Signal> = {}): S7Signal => ({
  name: `"${name}"`, second: "", type: "Bool", address: "%I1.0", comment: "", shape: "input", device: "Szafa", module: "DI", safety: "", what: "", unit: "", spare: false, ...more,
});
const now = (value: string, forced = false): S7Reading => ({ value, type: "Bool", forced });
const group = (signals: HmiItem["signals"], more: Partial<HmiItem> = {}): HmiItem => ({ id: "g", kind: "signals", x: 10, y: 20, signals, ...more });
const drawing = (items: HmiItem[]): Hmi => ({ format: 1, symbols: [], screens: [{ id: "s", width: 800, height: 600, items }] });
const many = (n: number) => Array.from({ length: n }, (_, i) => ({ to: `"S${i}"` }));

describe("groups of signals in a drawing", () => {
  it("are read, and refused when they are too big", () => {
    const wrong = (items: HmiItem[]) => {
      const read = parseHmi(JSON.stringify(drawing(items)));
      return "error" in read ? read.error : "";
    };
    expect(wrong([group(many(64), { columns: 8 })])).toBe("");
    expect(wrong([group(many(65))])).toContain("64");
    expect(wrong([group([{ to: " " }])])).toContain("nazwę");
    expect(wrong([group(many(2), { columns: 0 })])).toContain("columns");
    expect(wrong(Array.from({ length: 32 }, (_, i) => group(many(64), { id: `g${i}` })))).toContain("2000");
  });

  it("have the size that the map reckons with", () => {
    expect(boxOf(group(many(9), { columns: 4 }), symbolsOf(null))).toEqual({ x: 10, y: 20, w: 96, h: 88 });
  });

  it("make a file that an older application refuses", () => {
    const file = (hmi: Hmi) => JSON.parse(sceneFile({ plant: "", hmi: JSON.stringify(hmi) })) as { version: number };
    expect(file(drawing([])).version).toBe(1);
    expect(file(drawing([group(many(1))])).version).toBe(2);
    expect(readSceneFile(JSON.stringify(file(drawing([group(many(1))]))), () => ({}))).toHaveProperty("hmi");
  });

  it("counts bytes and not letters", () => expect(bytesOf("żółw")).toBe(7));
});

describe("what is known about safety", () => {
  const guess = signal("A", { safety: "name", address: "%I2.1" });
  it("tells a guess from the hardware and from what a person has checked", () => {
    expect(sureOf(signal("A", { safety: "config" }), undefined)).toBe("config");
    expect(sureOf(guess, { to: '"A"' })).toBe("name");
    const confirmed = confirmation(guess, new Date("2026-01-31T10:00:00Z"));
    expect(confirmed).toBe("2026-01-31 %I2.1");
    expect(sureOf(guess, { to: '"A"', confirmed })).toBe("confirmed");
    expect(sureOf({ ...guess, address: "%I12.1" }, { to: '"A"', confirmed })).toBe("stale");
    expect(sureOf(undefined, { to: '"A"', confirmed })).toBe("stale");
  });

  it("says in words what is unusual", () => {
    const stop = signal("A", { safety: "config", what: "estop", second: '"B"' });
    expect(unusual(stop, now("TRUE"), now("TRUE"), "TRUE")).toEqual([]);
    expect(unusual(stop, now("TRUE", true), now("FALSE"), "TRUE")).toHaveLength(3);
    expect(unusual({ ...stop, safety: "name" }, now("FALSE"), null, undefined)).toEqual([]);
    expect(unusual(stop, null, null, "TRUE")).toEqual([]);
  });
});

describe("places", () => {
  it("knows where both channels are, and what is without a place", () => {
    const spots = spotsOf(drawing([group([{ to: '"A_1"', second: '"A_2"' }])]));
    expect(spots.get('"a_2"')).toMatchObject({ screen: "s", item: "g" });
    expect(byDevice([signal("B", { unit: "10M1" }), signal("C", { unit: "2M1" }), signal("D", { unit: "2M1" })]).map((g) => [g.name, g.signals.length])).toEqual([["2M1", 2], ["10M1", 1]]);
    expect(matching([signal("A", { comment: "Stop awaryjny" }), signal("B")], "stop %I1")).toHaveLength(1);
  });

  it("shortens the name of a group that has another one beside it", () => {
    const free = rooms([group([], { id: "a", x: 0 }), group([], { id: "b", x: 40 }), group([], { id: "c", x: 60, y: 300 })]);
    expect([...free]).toEqual([["a", 40], ["b", Infinity], ["c", Infinity]]);
    expect(fitting("07BG105", 40)).toBe("…G105");
    expect(fitting("07BG105", Infinity)).toBe("07BG105");
  });

  it("puts signals into the group under the pointer, else into new ones", () => {
    const items = [group([{ to: '"A"' }])];
    expect(dropped(items, [signal("B")], "x", [0, 0], "g")).toHaveLength(1);
    const fresh = dropped(items, Array.from({ length: 70 }, (_, i) => signal(`N${i}`)), "x", [103, 98], null);
    expect(fresh.map((i) => i.signals?.length)).toEqual([1, 64, 6]);
    expect(fresh[1]).toMatchObject({ x: 100, y: 100, label: "x" });
    expect(new Set(fresh.map((i) => i.id)).size).toBe(3);
    // A full group takes no more.
    expect(dropped([group(many(64))], [signal("B")], "x", [0, 0], "g")).toHaveLength(2);
  });
});

describe("what a contact stops", () => {
  const all = [signal("07SH1_1", { second: '"07SH1_2"', safety: "config" }), signal("08SH1")];
  it("finds the signal of a contact, and says when only the name fits", () => {
    expect(stemOf('"Wejscia F"."_07SH1"')).toBe("07sh1");
    expect(stemOf('"X"."112112SH1"')).toBe("112sh1");
    expect(linked('"07SH1_2"', all)).toMatchObject({ sure: true });
    expect(linked('"Wejscia F"."07SH1"', all)).toMatchObject({ sure: false, signal: { name: '"07SH1_1"' } });
    expect(linked('"Wejscia F"."08SH1"', all)).toBeNull();
  });

  it("gathers contacts with the same drives and judges a guess", () => {
    const one = (name: string, drives: string[]) => ({ name, label: "", value: "FALSE", drives, changed: [] });
    const effects: S7Effects = { sources: [one("a", ["M1"]), one("b", ["M2", "M1"]), one("c", ["M1", "M2"]), one("d", [])], dead: [], unknown: [], assumed: 0, cut: false };
    expect(zonesOf(effects).map((z) => [z.drives.length, z.sources.length])).toEqual([[2, 2], [1, 1]]);
    expect(judged(new Set(["M1", "M3"]), ["M1", "M2"])).toEqual({ hit: ["M1"], missed: ["M2"], extra: ["M3"] });
    expect(ofDriveSignal(signal("07M1STO", { what: "sto" }), "07M1")).toBe(true);
    expect(ofDriveSignal(signal("07M1STO", { what: "sto" }), "")).toBe(false);
  });
});
