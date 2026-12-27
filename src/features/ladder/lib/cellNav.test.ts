import { describe, expect, it } from "vitest";
import { nextCell, type CellBox } from "./cellNav";

const box = (id: string, left: number, top: number, w = 88, h = 80): CellBox => ({
  id,
  left,
  top,
  right: left + w,
  bottom: top + h,
});

// a ─┬─ b ──┬─ c ──── q1
//    └─ d ──┘     └── q2
// next network: e ─── q3
const boxes = [
  box("a", 0, 0),
  box("b", 120, 0),
  box("d", 120, 80),
  box("c", 240, 0),
  box("q1", 600, 0),
  box("q2", 600, 80),
  box("e", 0, 220),
  box("q3", 600, 220),
];

describe("arrow keys", () => {
  it("walk along a row", () => {
    expect(nextCell(boxes, "a", "right")).toBe("b");
    expect(nextCell(boxes, "b", "right")).toBe("c");
    expect(nextCell(boxes, "c", "left")).toBe("b");
  });

  it("go down into a branch and back", () => {
    expect(nextCell(boxes, "b", "down")).toBe("d");
    expect(nextCell(boxes, "d", "up")).toBe("b");
    expect(nextCell(boxes, "q1", "down")).toBe("q2");
  });

  it("go on to the next network", () => {
    expect(nextCell(boxes, "a", "down")).toBe("d");
    expect(nextCell(boxes, "d", "down")).toBe("e");
    expect(nextCell(boxes, "q2", "down")).toBe("q3");
  });

  it("stay in the row before any other row", () => {
    expect(nextCell(boxes, "d", "right")).toBe("q2");
  });

  it("stop at the edge", () => {
    expect(nextCell(boxes, "e", "down")).toBeNull();
    expect(nextCell(boxes, "a", "up")).toBeNull();
  });

  it("start at the first cell when nothing is chosen", () => {
    expect(nextCell(boxes, "", "right")).toBe("a");
    expect(nextCell([], "", "right")).toBeNull();
  });
});
