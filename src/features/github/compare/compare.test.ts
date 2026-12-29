import { describe, expect, it } from "vitest";
import type { LadderElement, PlcProgramUnit, ProjectFile, Rung, RungNode } from "../../../shared/types";
import { inOrder } from "./elements";
import { diffNetworks, diffPrograms, diffTags } from "./projects";

const contact = (id: string, index: number, type: "contact_no" | "contact_nc" = "contact_no"): LadderElement => ({ type, id, address: { area: "discrete", index } });
const coil = (id: string, index: number): LadderElement => ({ type: "coil", id, address: { area: "coil", index } });
const ton = (preset_ms: number): LadderElement => ({ type: "ton", id: "t", preset_ms, timer_index: 0 });
const rung = (id: string, elements: RungNode[], more: Partial<Rung> = {}): Rung => ({ id, comment: "", elements, or_branches: [], enabled: true, ...more });
const unit = (rungs: Rung[], more: Partial<PlcProgramUnit> = {}): PlcProgramUnit => ({
  id: "p", name: "Motor", kind: "program", description: "", calls: [],
  program: { name: "Motor", version: "1", description: "", rungs, metadata: {} }, ...more,
});
const project = (programs: PlcProgramUnit[], tags: unknown[] = []) => ({ programs, tags }) as unknown as ProjectFile;

const kinds = (before: Rung[], after: Rung[]) => diffNetworks(unit(before), unit(after)).map((r) => [r.kind, r.before?.number ?? 0, r.after?.number ?? 0]);
const one = (before: Rung, after: Rung) => diffNetworks(unit([before]), unit([after]))[0]!;
const marks = (m: ReadonlyMap<string, { kind: string }> | undefined) => Object.fromEntries([...(m ?? [])].map(([id, { kind }]) => [id, kind]));

describe("networks side by side", () => {
  const [a, b, c] = [rung("a", [contact("1", 1), coil("2", 1)]), rung("b", [contact("3", 2), coil("4", 2)]), rung("c", [contact("5", 3), coil("6", 3)])];

  it("keeps a removed network where it was and a new one where it is", () => {
    const fresh = rung("n", [contact("7", 9), coil("8", 9)]);
    expect(kinds([a, b, c], [a, fresh, c])).toEqual([["same", 1, 1], ["removed", 2, 0], ["added", 0, 2], ["same", 3, 3]]);
    expect(kinds([a], [])).toEqual([["removed", 1, 0]]);
    expect(kinds([], [a])).toEqual([["added", 0, 1]]);
  });

  it("does not call the networks below an inserted one moved, only the one that has moved", () => {
    expect(kinds([a, b, c], [rung("n", [coil("x", 7)]), a, b, c]).map(([kind]) => kind)).toEqual(["added", "same", "same", "same"]);
    expect(kinds([a, b, c], [c, a, b])).toEqual([["moved", 3, 1], ["same", 1, 2], ["same", 2, 3]]);
  });

  it("finds a network again after an import gave everything new ids", () => {
    const again = rung("zz", [contact("q", 1), coil("w", 1)]);
    expect(kinds([a, b], [b, again]).map(([kind]) => kind).sort()).toEqual(["moved", "same"]);
    const edited = rung("yy", [contact("q", 1), contact("e", 8), coil("w", 1)]);
    const row = one(a, edited);
    expect(row.kind).toBe("changed");
    expect([marks(row.before?.marks), marks(row.after?.marks)]).toEqual([{}, { e: "added" }]);
  });
});

describe("elements of one network", () => {
  it("marks what came, went and changed, each on its side", () => {
    const row = one(rung("a", [contact("1", 1), contact("2", 2), ton(2000)]), rung("a", [contact("1", 1, "contact_nc"), contact("3", 3), ton(5000)]));
    expect(marks(row.before?.marks)).toEqual({ "1": "changed", "2": "removed", t: "changed" });
    expect(marks(row.after?.marks)).toEqual({ "1": "changed", "3": "added", t: "changed" });
    expect(row.after?.marks.get("t")?.text).toContain("2 s → 5 s");
    expect(row.notes).toHaveLength(4);
  });

  it("sees an element that changed its place or its branch", () => {
    const swapped = one(rung("a", [contact("1", 1), contact("2", 2), contact("3", 3)]), rung("a", [contact("3", 3), contact("1", 1), contact("2", 2)]));
    expect(marks(swapped.after?.marks)).toEqual({ "3": "moved" });
    const group = (...branches: LadderElement[][]): RungNode => ({ type: "parallel", id: "g", branches });
    const aside = one(rung("a", [contact("1", 1), contact("2", 2), coil("q", 0)]), rung("a", [group([contact("1", 1)], [contact("2", 2)]), coil("q", 0)]));
    expect(aside.kind).toBe("changed");
    expect(Object.values(marks(aside.after?.marks))).toContain("moved");
    expect(marks(aside.after?.marks).q).toBeUndefined();
  });

  it("does not mark the branches below one that was removed", () => {
    const branch = (...n: number[]) => n.map((i) => [contact(`c${i}`, i)]);
    const row = one(rung("a", [coil("q", 0)], { or_branches: branch(1, 2, 3) }), rung("a", [coil("q", 0)], { or_branches: branch(2, 3) }));
    expect([marks(row.before?.marks), marks(row.after?.marks)]).toEqual([{ c1: "removed" }, {}]);
  });

  it("says a comment, a switched off network and an empty branch in words", () => {
    const plain = rung("a", [coil("q", 0)]);
    expect(one(plain, { ...plain, comment: "Pompa" }).notes.join()).toContain("Pompa");
    expect(one(plain, { ...plain, enabled: false }).kind).toBe("changed");
    expect(one(plain, { ...plain, or_branches: [[]] }).notes).toHaveLength(1);
    expect(one(plain, structuredClone(plain)).kind).toBe("same");
  });
});

describe("a whole project", () => {
  it("names programs that came, went, changed and stayed", () => {
    const same = unit([rung("a", [coil("q", 0)])], { id: "s", name: "Same" });
    const main = (calls: string[]) => unit([], { id: "main", name: "Main", kind: "main", calls });
    const diff = diffPrograms(project([main(["s", "old"]), same, unit([], { id: "old", name: "Old" })]), project([main(["s", "new"]), same, unit([], { id: "new", name: "New" })]));
    expect(diff.map((p) => [p.name, p.kind])).toEqual([["Main", "changed"], ["Same", "same"], ["New", "added"], ["Old", "removed"]]);
    expect(diff[0]!.notes.join()).toContain("Same, Old → Same, New");
    expect(diffPrograms(null, project([same])).map((p) => p.kind)).toEqual(["added"]);
  });

  it("compares tags by id, then by address", () => {
    const tag = (id: string, name: string, index: number) => ({ id, name, area: "discrete", index, data_type: "bool", comment: "", address_display: "" });
    const diff = diffTags(project([], [tag("1", "Start", 0), tag("2", "Stop", 1), tag("3", "Gone", 2)]), project([], [tag("1", "Run", 0), tag("9", "Stop", 1), tag("4", "New", 5)]));
    expect(diff.map((d) => [d.before?.name, d.after?.name, d.kind])).toEqual([["Start", "Run", "changed"], [undefined, "New", "added"], ["Gone", undefined, "removed"]]);
  });

  it("finds the longest run in order", () => {
    expect([...inOrder([2, 0, 1])].sort()).toEqual([1, 2]);
    expect(inOrder([]).size).toBe(0);
  });
});
