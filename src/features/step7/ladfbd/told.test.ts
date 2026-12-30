import { describe, expect, it } from "vitest";
import type { MirrorGraph } from "../../../shared/types/mirror";
import { layoutGraph } from "./graphLayout";
import { about, joinTargets } from "./told";

const fbd: MirrorGraph = {
  parts: [
    { id: 1, name: "A", card: 2, reads: { in1: '"Start"' } },
    { id: 2, name: "O", card: 2, reads: { in1: '"Auto"' } },
  ],
  wires: [],
} as unknown as MirrorGraph;

describe("a network for a reader", () => {
  it("says the chosen element, its operands and its place", () => {
    expect(about(fbd, new Set())).toBe("");
    expect(about(fbd, new Set([1]))).toMatch(/in1 "Start", 1 z 2$/);
    expect(about(fbd, new Set([1, 2]))).toBe("Zaznaczono elementów: 2");
  });

  it("lists where a line can go, so that nobody has to drag it", () => {
    const goals = joinTargets(fbd, false, layoutGraph(fbd, false), "n1", 1, [] as never);
    expect(goals.length).toBeGreaterThan(0);
    expect(goals.every((g) => g.pin === "out" && g.aim.spot.id === 2)).toBe(true);
    expect(new Set(goals.map((g) => g.label)).size).toBe(goals.length);
  });
});
