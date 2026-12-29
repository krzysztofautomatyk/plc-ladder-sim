import { describe, expect, it } from "vitest";
import { assumptions, described, grouped, put, question, same, standing } from "./signals";

describe("signals of a plant", () => {
  it("keeps the places of the entries in their groups", () => {
    const found = grouped([{ group: "A", n: 1 }, { n: 2 }, { group: "A", n: 3 }]);
    expect(found.map((g) => [g.group, g.all.map((e) => e.at)])).toEqual([["A", [0, 2]], ["", [1]]]);
  });

  it("knows the same value in other words", () => {
    expect([same("1", "TRUE"), same("false", "FALSE"), same("5", "5.0"), same("T#1s", "T#2s"), same("0", "")]).toEqual([true, true, true, false, false]);
  });

  it("does not miss before the start what comes with it", () => {
    const say = (holds: boolean, error: string | null = null) => ({ value: "", holds, error, missing: [] });
    const late = { label: "", when: "", withinMs: 3000 };
    expect(standing(late, say(false), null)).toBe("later");
    expect(standing(late, say(false), 2000)).toBe("later");
    expect(standing(late, say(false), 3000)).toBe("no");
    expect(standing({ label: "", when: "" }, say(false), null)).toBe("no");
    expect(standing(late, say(true), null)).toBe("yes");
    expect(standing(late, say(false, "x"), null)).toBe("unknown");
    expect(standing(late, undefined, null)).toBe("unknown");
  });

  it("counts what was assumed, about safety by itself", () => {
    const plan = { name: "", spacing: 1, initial: [{ to: "a", value: "1", assumed: true, origin: "safety" as const }, { to: "b", value: "1" }], links: [{ to: "c", when: "", assumed: true }] };
    expect(assumptions(plan)).toEqual({ all: 2, safety: 1 });
    expect(assumptions(null)).toEqual({ all: 0, safety: 0 });
    // Safety is assumed even where nobody has said so.
    expect(assumptions({ name: "", spacing: 1, links: [{ to: "c", when: "", origin: "safety" }] })).toEqual({ all: 1, safety: 1 });
  });

  it("puts, adds and removes an entry", () => {
    expect([put([1, 2], 1, 5), put([1], 1, 2), put([1, 2], 0, null), put(undefined, 0, 1)]).toEqual([[1, 5], [1, 2], [2], [1]]);
  });

  it("asks what a place needs to give the wanted value", () => {
    const at = (how: "assign" | "set" | "reset" | "value", condition = "a") => ({ item: 1, network: 1, how, at: "", operand: "", condition, edge: false, needs: [], line: 0, text: "" });
    expect([question(at("assign"), "TRUE"), question(at("set"), "FALSE"), question(at("reset"), "TRUE"), question(at("reset"), "FALSE")]).toEqual(["a", "NOT (a)", "NOT (a)", "a"]);
    expect([question(at("value"), "TRUE"), question(at("assign"), "= 5 (5)"), question(at("assign", ""), "TRUE")]).toEqual(["", "", ""]);
  });

  it("knows what the description of the plant sets", () => {
    const plan = { name: "", spacing: 1, initial: [{ to: '"A"', value: "TRUE" }], links: [{ to: '"a"', when: "" }] };
    expect(described(plan, '"a"')).toHaveLength(2);
    expect(described(plan, '"b"')).toEqual([]);
    expect(described(null, '"b"')).toEqual([]);
  });
});
