import { describe, expect, it } from "vitest";
import { inside, walk } from "./menu";

describe("walking through a menu", () => {
  it("goes round at both ends", () => {
    expect(walk("ArrowDown", 2, 3)).toBe(0);
    expect(walk("ArrowUp", 0, 3)).toBe(2);
    expect(walk("ArrowDown", -1, 3)).toBe(0);
    expect(walk("ArrowUp", -1, 3)).toBe(2);
  });
  it("jumps to the ends and leaves other keys alone", () => {
    expect(walk("Home", 2, 3)).toBe(0);
    expect(walk("End", 0, 3)).toBe(2);
    expect(walk("a", 0, 3)).toBeNull();
    expect(walk("ArrowDown", 0, 0)).toBeNull();
  });
});

describe("the place of a menu", () => {
  it("stays under its button while there is room, and inside the window otherwise", () => {
    expect(inside(424, 270, 1440)).toBe(424);
    expect(inside(900, 270, 1024)).toBe(748);
    expect(inside(-20, 270, 1024)).toBe(6);
  });
});
