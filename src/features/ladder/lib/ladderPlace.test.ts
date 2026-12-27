import { describe, expect, it } from "vitest";
import type { LadderElement, Rung, RungNode } from "../../../shared/lib/types";
import { makeParallelGroup } from "./ladderEdit";
import {
  moveToSlot,
  openBranch,
  pick,
  placeFragment,
  removeFromRung,
  slotAfter,
  type DropSlot,
} from "./ladderPlace";

const c = (id: string): LadderElement => ({
  type: "contact_no", id, address: { area: "discrete", index: 0 },
});
const q = (id: string): LadderElement => ({ type: "coil", id, address: { area: "coil", index: 0 } });
const g = (id: string, ...branches: string[][]) =>
  makeParallelGroup(id, branches.map((b) => b.map(c)));
const rung = (id: string, elements: RungNode[], or: string[][] = []): Rung => ({
  id, comment: "", enabled: true, elements, or_branches: or.map((b) => b.map(c)),
});

/** A network as text: "[a|b] c (d|e) →q". Order of coils and contacts is kept. */
function draw(r: Rung): string {
  const branches = (bs: LadderElement[][]) => bs.map((b) => b.map((e) => e.id).join(" ")).join("|");
  const or = r.or_branches.length ? [`[${branches(r.or_branches)}]`] : [];
  return [
    ...or,
    ...r.elements.map((n) =>
      n.type === "parallel" ? `(${branches(n.branches)})` : n.type === "coil" ? `→${n.id}` : n.id,
    ),
  ].join(" ");
}
const move = (rungs: Rung[], ids: string[], slot: DropSlot) => moveToSlot(rungs, ids, slot)?.map(draw) ?? null;

describe("moving elements to a slot", () => {
  const series = () => rung("r", [c("a"), c("b"), c("d"), q("q")]);

  it.each<[number, string | null]>([
    [0, null],
    [1, null],
    [2, "b a d →q"],
    [3, "b d a →q"],
    [Infinity, "b d a →q"],
  ])("moves along the series to slot %s", (index, expected) => {
    const out = move([series()], ["a"], { rungId: "r", kind: "series", index });
    expect(out).toEqual(expected === null ? null : [expected]);
  });

  it("moves several elements at once in drawing order", () => {
    expect(move([series()], ["d", "a"], { rungId: "r", kind: "series", index: 2 })).toEqual(["b a d →q"]);
  });

  it("moves into another network and leaves the coil of the source", () => {
    const rungs = [series(), rung("s", [c("x"), q("y")])];
    expect(move(rungs, ["b"], { rungId: "s", kind: "series", index: 0 })).toEqual(["a d →q", "b x →y"]);
  });

  it("moves into and out of branches and dissolves a group with one branch", () => {
    const rungs = [rung("r", [g("p", ["a"], ["b"]), c("d"), q("q")])];
    expect(move(rungs, ["d"], { rungId: "r", kind: "par", groupId: "p", branch: 1, index: 0 })).toEqual(["(a|d b) →q"]);
    expect(move(rungs, ["b"], { rungId: "r", kind: "series", index: 2 })).toEqual(["a d b →q"]);
    expect(move(rungs, ["b"], { rungId: "r", kind: "par", groupId: "p", branch: 0, index: 1 })).toEqual(["a b d →q"]);
  });

  it("dissolves the leading OR block into the start of the series", () => {
    const rungs = [rung("r", [c("s"), q("q")], [["a"], ["b"]])];
    expect(move(rungs, ["b"], { rungId: "r", kind: "series", index: 1 })).toEqual(["a s b →q"]);
  });

  it("opens a branch beside an element, a group and an OR branch", () => {
    const beside = (targetId: string): DropSlot => ({ rungId: "r", kind: "beside", targetId });
    expect(move([series()], ["a"], beside("d"))).toEqual(["b (d|a) →q"]);
    expect(move([rung("r", [c("x"), g("p", ["a"], ["b"]), q("q")])], ["x"], beside("a"))).toEqual(["(a|x|b) →q"]);
    expect(move([rung("r", [c("x"), q("q")], [["a"], ["b"]])], ["x"], beside("b"))).toEqual(["[a|b|x] →q"]);
    expect(move([series()], ["a"], beside("a"))).toBeNull();
    expect(move([series()], ["a"], beside("q"))).toBeNull();
  });

  it("puts elements before the leading OR block, which becomes a group", () => {
    const rungs = [rung("r", [c("s"), q("q")], [["a"], ["b"]])];
    expect(move(rungs, ["s"], { rungId: "r", kind: "start" })).toEqual(["s (a|b) →q"]);
  });

  it("never puts a group into a branch", () => {
    const rungs = [rung("r", [g("p", ["a"], ["b"]), g("k", ["x"], ["y"])])];
    expect(move(rungs, ["p"], { rungId: "r", kind: "par", groupId: "k", branch: 0, index: 0 })).toBeNull();
    expect(move(rungs, ["p"], { rungId: "r", kind: "series", index: 2 })).toEqual(["(x|y) (a|b)"]);
  });

  it("reorders coils and never re-sorts a coil that stands inside the series", () => {
    const stack = [rung("r", [c("a"), q("q"), q("k")])];
    expect(move(stack, ["k"], { rungId: "r", kind: "coil", index: 0 })).toEqual(["a →k →q"]);
    const middle = [rung("r", [c("a"), q("q"), c("b"), q("k"), c("d")])];
    expect(move(middle, ["d"], { rungId: "r", kind: "series", index: 0 })).toEqual(["d a →q b →k"]);
  });

  it("keeps coils of the same network in place and takes them along to another", () => {
    const rungs = [series(), rung("s", [c("x")])];
    expect(move(rungs, ["a", "q"], { rungId: "r", kind: "series", index: 3 })).toEqual(["b d a →q", "x"]);
    expect(move(rungs, ["a", "q"], { rungId: "s", kind: "series", index: 0 })).toEqual(["b d", "a x →q"]);
  });

  it("does not change what it was given", () => {
    const rungs = [series()];
    const before = JSON.stringify(rungs);
    move(rungs, ["a"], { rungId: "r", kind: "series", index: 3 });
    expect(JSON.stringify(rungs)).toBe(before);
  });
});

describe("taking elements", () => {
  it("keeps a group that is chosen whole and flattens a part of one", () => {
    const rungs = [rung("r", [c("x"), g("p", ["a"], ["b", "d"]), q("q")])];
    const ids = (nodes: RungNode[]) => nodes.map((n) => n.id);
    expect(ids(pick(rungs, ["a", "b", "d"]).logic)).toEqual(["p"]);
    expect(ids(pick(rungs, ["p"]).logic)).toEqual(["p"]);
    expect(ids(pick(rungs, ["d", "b", "q"]).logic)).toEqual(["b", "d"]);
    expect(ids(pick(rungs, ["d", "b", "q"]).coils)).toEqual(["q"]);
  });

  it("takes the whole leading OR block as a group", () => {
    const { logic } = pick([rung("r", [], [["a"], ["b"]])], ["a", "b"]);
    expect(logic).toHaveLength(1);
    expect(logic[0]!.type).toBe("parallel");
  });
});

describe("removing elements", () => {
  it("never leaves an empty branch, which the compiler refuses", () => {
    const r = rung("r", [g("p", ["a"], ["b"], ["d"]), q("q")], [["x"], ["y"]]);
    expect(draw(removeFromRung(r, new Set(["b"])))).toBe("[x|y] (a|d) →q");
    expect(draw(removeFromRung(r, new Set(["a", "b"])))).toBe("[x|y] d →q");
    expect(draw(removeFromRung(r, new Set(["x"])))).toBe("y (a|b|d) →q");
    expect(draw(removeFromRung(r, new Set(["x", "y", "a", "b", "d", "q"])))).toBe("");
  });
});

describe("opening a branch around the selection", () => {
  const r = rung("r", [c("a"), c("b"), c("d"), g("p", ["x"], ["y"]), q("q")]);
  it.each<[string[], string | null]>([
    [["b"], "a (b|new) d (x|y) →q"],
    [["b", "d"], "a (b d|new) (x|y) →q"],
    [["d", "b"], "a (b d|new) (x|y) →q"],
    [["a", "d"], null],
    [["x", "y"], "a b d (x|y|new) →q"],
    [["x"], "a b d (x|new|y) →q"],
    [["d", "x"], null],
    [["q"], null],
  ])("around %s", (ids, expected) => {
    const out = openBranch(r, ids, [c("new")]);
    expect(out && draw(out)).toBe(expected);
  });
});

describe("inserting after an element", () => {
  it("finds the slot in the series, in branches and on the output rail", () => {
    const r = rung("r", [c("s"), g("p", ["a"], ["b"]), q("q"), q("k")], [["x"], ["y"]]);
    const put = (after: string, part: { logic: RungNode[]; coils: LadderElement[] }) =>
      draw(placeFragment([r], part, slotAfter(r, after)!)![0]!);
    const logic = { logic: [c("new")], coils: [] };
    expect(put("s", logic)).toBe("[x|y] s new (a|b) →q →k");
    expect(put("b", logic)).toBe("[x|y] s (a|b new) →q →k");
    expect(put("x", logic)).toBe("[x new|y] s (a|b) →q →k");
    expect(put("q", { logic: [], coils: [q("new")] })).toBe("[x|y] s (a|b) →q →new →k");
    expect(slotAfter(r, "missing")).toBeNull();
  });

  it("fills an empty network", () => {
    const out = placeFragment([rung("r", [])], { logic: [c("a")], coils: [q("q")] }, { rungId: "r", kind: "series", index: 0 });
    expect(out!.map(draw)).toEqual(["a →q"]);
  });
});
