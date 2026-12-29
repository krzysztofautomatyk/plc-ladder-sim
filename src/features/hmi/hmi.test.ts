import { describe, expect, it } from "vitest";
import { parsePlan } from "../sim7/plant";
import type { S7Said } from "../../shared/types/s7";
import {
  aligned,
  along,
  asked,
  boxOf,
  colorOf,
  copies,
  filled,
  freeId,
  LIBRARY,
  ofDrive,
  ordered,
  parseHmi,
  readSceneFile,
  resized,
  resizedTurned,
  rulesOf,
  sceneFile,
  shownOf,
  symbolsOf,
  tidy,
  usedBy,
  withItems,
  withSymbol,
  written,
  type DriveNow,
} from "./hmi";
import type { Hmi, HmiItem } from "./types";

const lamp: HmiItem = { id: "h1", kind: "symbol", use: "lamp", x: 10, y: 20, with: { on: '"DB".a OR "DB".b' } };
const hmi: Hmi = { format: 1, symbols: [], screens: [{ id: "s", width: 800, height: 600, items: [lamp] }] };
const symbols = symbolsOf(hmi);
const said = (holds: boolean, error: string | null = null): S7Said => ({ value: holds ? "TRUE" : "FALSE", holds, error, missing: [] });
const drive = (state: DriveNow["state"]): DriveNow => ({ state, speed: 0, setpoint: 0, metres: 0, control: 0, status: 0 });

describe("reading a visualization", () => {
  it("keeps a good one", () => {
    const read = parseHmi(JSON.stringify(hmi));
    expect("hmi" in read && read.hmi.screens?.[0]?.items?.[0]).toMatchObject({ id: "h1", x: 10 });
  });

  it.each([
    ["{", "JSON"],
    ["[]", "obiektem"],
    [JSON.stringify({ screens: {} }), "listami"],
    [JSON.stringify({ symbols: [{ id: "a", w: 1, h: 1 }] }), "svg"],
    [JSON.stringify({ symbols: [{ id: "a", w: 0, h: 1, svg: "" }] }), "w, h"],
    [JSON.stringify({ screens: [{ id: "a", width: 5, height: 500 }] }), "wymiary"],
    [JSON.stringify({ screens: [{ id: "a", width: 500, height: 500, items: [{ id: "x" }, { id: "x" }] }] }), "dwa elementy"],
    [JSON.stringify({ screens: [{ id: "a", width: 500, height: 500, items: [{ id: "x", rules: [{}] }] }] }), "reguł"],
    [JSON.stringify({ screens: [{ id: "a", width: 500, height: 500, items: [{ id: "x", points: [1] }] }] }), "punkty"],
    [JSON.stringify({ screens: [{ id: "a", width: 500, height: 500, items: [{ id: "x", with: { on: 5 } }] }] }), "parametry"],
  ])("says what is wrong with %s", (text, word) => {
    const read = parseHmi(text);
    expect("error" in read ? read.error : "").toContain(word);
  });

  it("knows the built-in symbols, and own ones before them", () => {
    expect(LIBRARY.length).toBeGreaterThan(10);
    const own = { ...symbols.get("lamp")!, name: "Moja" };
    expect(symbolsOf(withSymbol(hmi, own)).get("lamp")?.name).toBe("Moja");
    expect(usedBy(hmi, "lamp")).toBe(1);
  });
});

describe("what an item looks like", () => {
  it("puts the variables of the item into the rules of its symbol", () => {
    expect(filled("{on} AND NOT {off}", { on: "A", off: "B OR C" })).toBe("(A) AND NOT (B OR C)");
    expect(filled("{on}", {})).toBeNull();
    expect(filled("{constructor}", {})).toBeNull();
    expect(asked([lamp], symbols, null)).toEqual(['("DB".a OR "DB".b)']);
  });

  it("asks for the sensors of a track and for a bit that a click turns", () => {
    const read = parsePlan(JSON.stringify({ tracks: [{ name: "T", length: 5, drive: "", sensors: [{ to: "%I0.0", from: 1, until: 2 }] }] }));
    const plan = "plan" in read ? read.plan : null;
    expect(asked([{ id: "t", kind: "track", track: "T", x: 0, y: 0, action: { do: "toggle", to: "%I0.1" } }], symbols, plan)).toEqual(["%I0.1", "%I0.0"]);
  });

  it("lets the last fulfilled rule win and keeps what others have said", () => {
    const rules = rulesOf({ ...lamp, rules: [{ layer: "lens", when: "X", blink: true }, { when: "Y", opacity: 0.5 }] }, symbols.get("lamp"));
    const { looks } = shownOf(rules, () => said(true), undefined);
    expect(looks.get("lens")).toEqual({ fill: "#22a45d", blink: true });
    expect(looks.get("")).toEqual({ opacity: 0.5 });
  });

  it("does not show an unknown condition as false", () => {
    const rules = rulesOf(lamp, symbols.get("lamp"));
    expect(shownOf(rules, () => said(false, "no"), undefined).unknown).toHaveLength(1);
    expect(shownOf(rules, () => undefined, undefined).unknown).toHaveLength(1);
    expect(shownOf(rules, () => said(false), undefined).unknown).toEqual([]);
  });

  it("knows how a drive is", () => {
    expect(ofDrive("@run", drive("running"))).toBe(true);
    expect(ofDrive("@fault", drive("running"))).toBe(false);
    expect(ofDrive("@run", undefined)).toBe(false);
    expect(ofDrive("@run", null)).toBeNull();
  });

  it("writes numbers and lets only colours into a style", () => {
    expect(written("12.345", 1)).toBe("12,3");
    expect(written("TRUE", 1)).toBe("TRUE");
    expect(colorOf("#abc")).toBe("#abc");
    expect(colorOf("url(http://x)")).toBeUndefined();
    expect(colorOf("red;background:url(x)")).toBeUndefined();
  });
});

describe("places", () => {
  it("follows a track around a corner", () => {
    const points: [number, number][] = [[0, 0], [100, 0], [100, 100]];
    expect(along(points, 0.25)).toEqual({ x: 50, y: 0, angle: 0 });
    expect(along(points, 0.75)).toEqual({ x: 100, y: 50, angle: 90 });
    expect(along(points, 7).y).toBe(100);
    expect(along([], 0.5)).toEqual({ x: 0, y: 0, angle: 0 });
  });

  it("changes the size at a handle, with the grid and with the same shape", () => {
    const box = { x: 0, y: 0, w: 100, h: 50 };
    expect(resized(box, "se", 13, 13, false, false)).toEqual({ x: 0, y: 0, w: 110, h: 60 });
    expect(resized(box, "nw", 200, 200, false, true)).toEqual({ x: 96, y: 46, w: 4, h: 4 });
    expect(resized(box, "e", 100, 0, true, true)).toEqual({ x: 0, y: 0, w: 200, h: 100 });
  });

  it("keeps the opposite side of a turned item where it is", () => {
    // Turned by 90°, its right side points down.
    const next = resizedTurned({ x: 0, y: 0, w: 100, h: 20 }, 90, "e", 0, 40, false, true);
    expect(next.w).toBe(140);
    expect(next.y + next.h / 2 - next.w / 2).toBe(-40);
    expect(next.x + next.w / 2).toBe(50);
  });

  it("knows how much room an item takes", () => {
    expect(boxOf(lamp, symbols)).toEqual({ x: 10, y: 20, w: 24, h: 24 });
    expect(boxOf({ id: "t", kind: "track", x: 100, y: 0, width: 2, points: [[0, 0], [50, 10]] }, symbols)).toEqual({ x: 95, y: -5, w: 60, h: 20 });
  });
});

describe("changing", () => {
  const two = [lamp, { ...lamp, id: "h2", x: 200 }];
  it("copies with ids of their own", () => {
    expect(copies(two, two).map((i) => [i.id, i.x])).toEqual([["h1_1", 30], ["h2_1", 220]]);
    expect(freeId("motor_3", ["motor_1"])).toBe("motor_2");
  });

  it("orders, aligns and leaves the other screens alone", () => {
    expect(ordered(two, new Set(["h1"]), true).map((i) => i.id)).toEqual(["h2", "h1"]);
    expect(aligned(two, new Set(["h1", "h2"]), "right", symbols).map((i) => i.x)).toEqual([200, 200]);
    expect(aligned(two, new Set(["h1"]), "right", symbols)).toBe(two);
    expect(withItems(hmi, "other", () => [])).toEqual(hmi);
  });

  it("saves nothing that says nothing, but keeps a zero", () => {
    expect(tidy({ a: "", b: undefined, c: 0, d: [], e: false, f: "x" })).toEqual({ c: 0, f: "x" });
  });
});

describe("the file for a colleague", () => {
  const texts = { plant: JSON.stringify({ name: "L", spacing: 1 }), hmi: JSON.stringify(hmi) };
  it("comes back as it was", () => {
    const read = readSceneFile(sceneFile(texts), parsePlan);
    expect(read).toEqual({ plant: texts.plant, hmi: texts.hmi });
    expect(readSceneFile(sceneFile({ ...texts, hmi: "" }), parsePlan)).toMatchObject({ hmi: null });
  });

  it("refuses what is something else", () => {
    const wrong = (text: string) => {
      const read = readSceneFile(text, parsePlan);
      return "error" in read ? read.error : "";
    };
    expect(wrong("x")).toContain("JSON");
    expect(wrong("{}")).toContain("plc-scene");
    expect(wrong('{"schema":"plc-scene","version":3}')).toContain("nowszej");
    expect(wrong('{"schema":"plc-scene","version":1}')).toContain("pusty");
    expect(wrong('{"schema":"plc-scene","version":1,"plant":{"links":5}}')).toContain("links");
  });
});
