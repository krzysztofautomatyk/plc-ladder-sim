import { describe, expect, it } from "vitest";
import { mergeTags } from "./mergeTags";
import type { PlcSymbol } from "../types";

const tag = (id: string, name: string, index: number): PlcSymbol => ({
  id, name, area: "holding", index, data_type: "word", comment: "", address_display: `R${index}`,
});
const short = (tags: PlcSymbol[]) => tags.map((t) => `${t.id}:${t.name}:${t.index}`);

describe("mergeTags", () => {
  it("replaces by address and by name and keeps the others", () => {
    const table = [tag("a", "Level", 1), tag("b", "Limit", 2), tag("c", "Other", 3)];
    const merged = mergeTags(table, [tag("x", "Level_cm", 1), tag("y", "Limit", 9)]);
    expect(short(merged)).toEqual(["c:Other:3", "x:Level_cm:1", "y:Limit:9"]);
  });

  it("never gives an id twice", () => {
    const merged = mergeTags([tag("x", "Old", 1), tag("x_2", "Older", 2)], [tag("x", "New", 3)]);
    expect(short(merged)).toEqual(["x:Old:1", "x_2:Older:2", "x_3:New:3"]);
  });
});
