import { describe, expect, it } from "vitest";
import {
  append,
  lastEdges,
  MAX_SAMPLES,
  nextEdge,
  noSamples,
  sampleAt,
  spanAt,
  stepPath,
  tickStep,
  valueAt,
  valueRange,
  type Samples,
} from "./trendChart";

/** A sample every 10 ms. */
const row = (...values: (number | null)[]): Samples => ({
  ms: values.map((_, i) => i * 10), breaks: values.map((_, i) => i === 0), values: [values],
});
const y = (v: number) => (v ? 0 : 20);
const line = (s: Samples, t0: number, t1: number, width = 100) => stepPath(s, 0, { t0, t1, width }, y, 20).line;

describe("collecting", () => {
  it("adds samples with their breaks and drops the oldest over the limit", () => {
    const one = append(noSamples(1), { ms: [0, 5], starts: [0], values: [[1, 0]] });
    const two = append(one, { ms: [90, 95], starts: [0], values: [[null, 1]] });
    expect(two).toEqual({ ms: [0, 5, 90, 95], breaks: [true, false, true, false], values: [[1, 0, null, 1]] });
    const many = Array.from({ length: MAX_SAMPLES }, (_, i) => 100 + i);
    const full = append(two, { ms: many, starts: [], values: [many] });
    expect([full.ms.length, full.ms[0], full.values[0]!.length]).toEqual([MAX_SAMPLES, 100, MAX_SAMPLES]);
  });
});

describe("the line", () => {
  it("holds a value until the next sample", () => {
    expect(line(row(0, 0, 1, 1, 0, 0), 0, 50)).toBe("M0 20H40V0H80V20H100");
  });

  it("shows a pulse of one scan even when a pixel covers many scans", () => {
    const values = Array.from({ length: 1000 }, (_, i) => (i === 500 ? 1 : 0));
    const path = line(row(...values), 0, 9990, 20);
    expect(path).toMatch(/V0V20/);
  });

  it("starts anew after a break and where a signal was not recorded yet", () => {
    const s = row(null, 1, 1, 0, 0);
    s.breaks[3] = true;
    expect(line(s, 0, 40)).toBe("M25 0H50M75 20H100");
  });

  it("closes the area to the floor", () => {
    expect(stepPath(row(0, 1, 1), 0, { t0: 0, t1: 20, width: 20 }, y, 20).area).toBe("M0 20V20H10V0H20V20Z");
  });

  it("begins at the left edge with the value from before it", () => {
    expect(line(row(1, 1, 1, 0, 0, 0), 15, 45, 60)).toBe("M0 0H30V20H60");
  });
});

describe("measuring", () => {
  const s = row(0, 1, 1, 1, 0, 0);
  it("reads the value and the length of a level under the cursor", () => {
    expect([sampleAt(s.ms, -1), sampleAt(s.ms, 25), valueAt(s, 0, 25)]).toEqual([-1, 2, 1]);
    expect(spanAt(s, 0, 25)).toEqual({ from: 10, to: 40, open: false });
    expect(spanAt(s, 0, 45)).toEqual({ from: 40, to: 50, open: true });
    expect(spanAt(s, 0, -5)).toBeNull();
  });

  it("knows nothing about the time when the PLC stood", () => {
    const t = { ...row(1, 1, 1), ms: [0, 10, 900], breaks: [true, false, true] };
    expect([valueAt(t, 0, 10), valueAt(t, 0, 500), valueAt(t, 0, 900)]).toEqual([1, null, 1]);
  });

  it("lists changes from the newest and goes from one to the next", () => {
    expect(lastEdges(s, [0], 10)).toEqual([{ row: 0, t: 40, value: 0 }, { row: 0, t: 10, value: 1 }]);
    expect([nextEdge(s, [0], 0, 1), nextEdge(s, [0], 10, 1), nextEdge(s, [0], 40, -1), nextEdge(s, [0], 10, -1)]).toEqual([10, 40, 10, null]);
  });

  it("scales to the visible values and keeps few marks", () => {
    expect(valueRange(row(9, 3, 5, 100), 0, 10, 25)).toEqual([3, 5]);
    expect([2, 5, 10, 30, 60].map((sec) => tickStep(sec * 1000))).toEqual([500, 1000, 2000, 5000, 10_000]);
  });
});
