import { describe, expect, it } from "vitest";
import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";
import type { PinValues } from "../../sim7/live";
import { layoutGraph } from "./graphLayout";
import { power } from "./power";

const part = (id: number, name: string, more: Partial<MirrorPart> = {}): MirrorPart => ({ id, name, reads: { operand: `#p${id}` }, ...more });
const values = (all: Record<string, string>): PinValues => new Map(Object.entries(all).map(([k, value]) => [k, { value, type: "Bool" }]));
const T = "TRUE";
const F = "FALSE";

describe("what is lit in a network that runs", () => {
  const rung: MirrorGraph = {
    parts: [part(1, "Contact"), part(2, "Contact", { negated: ["operand"] }), part(3, "Coil")],
    wires: [[0, "", 1, "in"], [1, "out", 2, "in"], [2, "out", 3, "in"]],
  };
  it("a contact shows its own condition, a coil the current, and the line behind it as well", () => {
    const { symbol, line } = power(rung, values({ "1|operand": F, "1|out": F, "2|operand": F, "2|out": F, "3|in": F, "3|operand": F }));
    expect(rung.parts.map(symbol)).toEqual(["cold", "hot", "cold"]);
    expect([line([0, ""]), line([1, "out"]), line([3, "out"])]).toEqual(["hot", "cold", "cold"]);
    const on = power(rung, values({ "1|operand": T, "1|out": T, "2|operand": F, "2|out": T, "3|in": T, "3|operand": T }));
    expect(rung.parts.map(on.symbol)).toEqual(["hot", "hot", "hot"]);
    expect(on.line([3, "out"])).toBe("hot");
  });
  it("nothing is lit in a network that did not run, not even the rail", () => {
    for (const pins of [undefined, values({})]) {
      const { symbol, line } = power(rung, pins);
      expect([line([0, ""]), ...rung.parts.map(symbol)]).toEqual(["", "", "", ""]);
    }
  });
  it("other coils show their bit", () => {
    const graph: MirrorGraph = { parts: [part(1, "NegCoil"), part(2, "SCoil")], wires: [[0, "", 1, "in"], [0, "", 2, "in"]] };
    const { symbol, line } = power(graph, values({ "1|in": T, "1|operand": F, "2|in": F, "2|operand": T }));
    expect(graph.parts.map(symbol)).toEqual(["cold", "hot"]);
    expect([line([1, "out"]), line([2, "out"])]).toEqual(["hot", "cold"]);
  });
  it("a forced bit is shown as it is forced", () => {
    const { symbol } = power(rung, values({ "3|in": F, "3|operand": F }), (name) => (name === "#p3" ? T : undefined));
    expect(symbol(rung.parts[2]!)).toBe("hot");
  });
  it("a timer shows its output, a box whether it ran, a comparison its result", () => {
    const graph: MirrorGraph = {
      parts: [part(1, "TON", { instance: '"T"', reads: {} }), part(2, "Move", { reads: { in: "1" } }), part(3, "Gt", { reads: {} })],
      wires: [[0, "", 1, "IN"], [1, "Q", 2, "en"]],
    };
    const { symbol, line } = power(graph, values({ "1|q": F, "2|en": F, "3|result": T, "3|out": F }));
    expect(graph.parts.map(symbol)).toEqual(["cold", "cold", "hot"]);
    expect(line([2, "eno"])).toBe("cold");
    expect(power(graph, values({ "1|q": T, "2|en": T })).line([2, "eno"])).toBe("hot");
  });
  it("where branches come together the line has the current of all below", () => {
    const branches: MirrorGraph = {
      parts: [part(1, "Contact"), part(2, "Contact"), part(3, "Contact"), { id: 4, name: "O", card: 3 }, part(5, "Coil")],
      wires: [[0, "", 1, "in"], [0, "", 2, "in"], [0, "", 3, "in"], [1, "out", 4, "in1"], [2, "out", 4, "in2"], [3, "out", 4, "in3"], [4, "out", 5, "in"]],
    };
    const { wires } = layoutGraph(branches, true);
    const { line } = power(branches, values({ "1|out": F, "2|out": F, "3|out": T, "4|out": T }));
    const up = wires.filter((w) => w.from === 2 && w.points[0]![0] === w.points[1]![0]);
    expect(up.map((w) => [w.also, line([w.from, w.out], ...(w.also ?? []))])).toEqual([[[[3, "out"]], "hot"]]);
  });
});
