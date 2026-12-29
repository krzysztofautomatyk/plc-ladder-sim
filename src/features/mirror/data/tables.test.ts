import { describe, expect, it } from "vitest";
import { cell, networkOf, sinceBase } from "./tables";

describe("tables of TIA Portal", () => {
  it("tell what has changed since the acceptance", () => {
    const rows = [
      ["A", "FB1", "Code", "1"],
      ["B", "FB2", "Code", "3"],
      ["D", "FB4", "Code", "5"],
    ];
    const base = { madeAt: "", rows: [["A", "FB1", "Code", "1"], ["B", "FB2", "Code", "2"], ["C", "FB3", "Code", "4"]] };
    expect(sinceBase({ rows, base }).map((c) => [c.row[0], c.state, c.was])).toEqual([
      ["A", "same", ""],
      ["B", "changed", "2"],
      ["D", "added", ""],
      ["C", "removed", "4"],
    ]);
    expect(sinceBase({ rows }).every((c) => c.state === "same")).toBe(true);
  });
  it("have words of ours, but keep the names of the project", () => {
    expect(cell("online", 1, "ObjectsDifferent")).toBe("różny");
    expect(cell("online", 0, "Read")).toBe("Read");
    expect(cell("safety", 1, "FB5 BlockOfflineSignature")).toBe("Sygnatura FB5");
    expect(cell("sums", 2, "Nowe")).toBe("Nowe");
  });
  it("lead to a network", () => {
    expect(networkOf("@Main ▶ NW3")).toBe(3);
    expect(networkOf("Interface")).toBe(0);
  });
});
