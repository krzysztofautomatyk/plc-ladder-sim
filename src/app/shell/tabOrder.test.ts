import { describe, expect, it } from "vitest";
import { arrange, moved, tabOrder } from "./tabOrder.svelte";

const tabs = (keys: string) => [...keys].map((key) => ({ key }));
const keys = (list: { key: string }[]) => list.map((t) => t.key).join("");

describe("the order of tabs", () => {
  it("has the pinned ones first and new ones last", () => {
    expect(keys(arrange(tabs("abcd"), { order: ["c", "a"], pinned: ["d"] }))).toBe("dcab");
    // A key of a tab that is closed takes no place.
    expect(keys(arrange(tabs("ab"), { order: ["x", "b", "a"], pinned: ["y"] }))).toBe("ba");
  });

  it("changes when one is dropped on another", () => {
    expect(moved(["a", "b", "c"], "a", "c", true).join("")).toBe("bca");
    expect(moved(["a", "b", "c"], "c", "a", false).join("")).toBe("cab");
    expect(moved(["a", "b"], "a", "x", true).join("")).toBe("ab");
  });

  it("pins what is dropped among pinned tabs, for each project apart", () => {
    tabOrder.open("p1");
    tabOrder.pin("a", true);
    tabOrder.move(["a", "b", "c"], "c", "a", false);
    expect([tabOrder.isPinned("c"), keys(tabOrder.sort(tabs("abc")))]).toEqual([true, "cab"]);
    tabOrder.move(["c", "a", "b"], "c", "b", true);
    expect(tabOrder.isPinned("c")).toBe(false);
    tabOrder.open("p2");
    expect(keys(tabOrder.sort(tabs("abc")))).toBe("abc");
  });
});
