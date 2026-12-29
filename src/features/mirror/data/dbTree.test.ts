import { describe, expect, it } from "vitest";
import { arrayOf, childrenOf, roots, rows, wayTo, type Resolve } from "./dbTree";
import type { MirrorMember } from "../../../shared/types/mirror";

const TYPES: Record<string, MirrorMember[]> = {
  Silnik: [
    { name: "Start", type: "Bool" },
    { name: "Czas pracy", type: "Int", start: "5" },
    { name: "Naped", type: '"Naped"' },
  ],
  Naped: [{ name: "Predkosc", type: "Real" }],
};
const resolve: Resolve = (name) => TYPES[name] ?? null;
const MEMBERS: MirrorMember[] = [
  { name: "Motor", type: '"Silnik"', members: [{ name: "Czas pracy", type: "Int", start: "9" }] },
  {
    name: "Tab",
    type: "Array[1..2] of Struct",
    members: [{ name: "Limit", type: "Int", elements: [["1", "60"], ["2", "70"]] }],
  },
  { name: "Linia", type: 'Array[0..1, 1..2] of "Naped"' },
  { name: "T1", type: "IEC_TIMER" },
];
const top = roots(MEMBERS, '"DB".');
const keys = (operand: string) => childrenOf(wayTo(operand, top, resolve).at(-1)!, resolve)!.map((n) => n.key);

describe("the tree of a data block", () => {
  it("has inside what the data type says, with the values of the block", () => {
    const motor = childrenOf(top[0]!, resolve)!;
    expect(motor.map((n) => n.key)).toEqual(['"DB".Motor.Start', '"DB".Motor."Czas pracy"', '"DB".Motor.Naped']);
    expect(motor[1]!.start).toBe("9");
    expect(keys('"DB".Motor.Naped')).toEqual(['"DB".Motor.Naped.Predkosc']);
    expect(keys('"DB".T1')).toContain('"DB".T1.ET');
  });

  it("has every element of an array, each with its own start value", () => {
    expect(keys('"DB".Tab')).toEqual(['"DB".Tab[1]', '"DB".Tab[2]']);
    const [limit] = childrenOf(wayTo('"DB".Tab[2]', top, resolve).at(-1)!, resolve)!;
    expect([limit!.key, limit!.start]).toEqual(['"DB".Tab[2].Limit', "70"]);
    expect(keys('"DB".Linia')).toEqual(['"DB".Linia[0,1]', '"DB".Linia[0,2]', '"DB".Linia[1,1]', '"DB".Linia[1,2]']);
    expect(arrayOf("Array[1..MAX] of Int")).toBeNull();
  });

  it("knows the way from the deepest member up to the block", () => {
    const way = wayTo('"DB".Motor.Naped.Predkosc', top, resolve);
    expect(way.map((n) => n.name)).toEqual(["Motor", "Naped", "Predkosc"]);
    expect(way.at(-1)!.parent).toBe('"DB".Motor.Naped');
    expect(way.map((n) => n.depth)).toEqual([0, 1, 2]);
    // As far as it is known.
    expect(wayTo('"DB".Motor.Nie_ma', top, resolve).map((n) => n.name)).toEqual(["Motor"]);
    expect(wayTo('"Inny".x', top, resolve)).toEqual([]);
  });

  it("shows what is open and waits for a type that is loaded", () => {
    const open = new Set(['"DB".Motor', '"DB".Motor.Naped']);
    expect(rows(top, open, resolve).map((r) => r.node.name)).toEqual(["Motor", "Start", "Czas pracy", "Naped", "Predkosc", "Tab", "Linia", "T1"]);
    const waiting = rows(top, open, () => undefined);
    expect([waiting.length, waiting[0]!.loading]).toEqual([4, true]);
  });
});
