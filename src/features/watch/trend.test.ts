/** What the time chart asks the PLC side for, on a backend of the test. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { TracePoint, TraceRead } from "../../shared/lib/types";

const backend = vi.hoisted(() => ({
  id: 0,
  points: [] as unknown[],
  reads: [] as number[],
  answers: [] as unknown[],
}));

vi.mock("../../shared/lib/api", () => ({
  api: {
    setTracePoints: vi.fn(async (points: TracePoint[]) => {
      backend.points = points;
      return { ok: true, data: ++backend.id };
    }),
    readTrace: vi.fn(async (from: number) => {
      backend.reads.push(from);
      return { ok: true, data: backend.answers.shift() };
    }),
  },
}));

const part = (next: number, more: boolean, ms: number[], values: number[][]): TraceRead => ({
  id: backend.id, next, more, ms, starts: from0(ms), values,
});
const from0 = (ms: number[]) => (ms[0] === 0 ? [0] : []);

beforeEach(() => {
  vi.resetModules();
  Object.assign(backend, { id: 0, points: [], reads: [], answers: [] });
});
const load = async () => (await import("./trend.svelte")).trend;

describe("the time chart", () => {
  it("records the first signals of the table and stops when it is closed", async () => {
    const trend = await load();
    trend.toggle(["I0", "T1", "R5.3", "Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]);
    expect(trend.signals).toHaveLength(8);
    expect(backend.points.slice(0, 3)).toEqual([
      { area: "discrete", index: 0, bit: null },
      { area: "holding", index: 2051, bit: null },
      { area: "holding", index: 5, bit: 3 },
    ]);
    trend.toggle([]);
    expect(backend.points).toEqual([]);
  });

  it("collects every part and asks next only for what is new", async () => {
    const trend = await load();
    trend.show(["Q0"]);
    await vi.waitFor(() => expect(trend.samples.values).toHaveLength(1));
    backend.answers = [part(2, true, [0, 5], [[0, 1]]), part(3, false, [10], [[0]]), part(3, false, [], [[]])];
    await trend.collect();
    expect(trend.samples).toMatchObject({ ms: [0, 5, 10], values: [[0, 1, 0]] });
    await trend.collect();
    expect(backend.reads).toEqual([0, 2, 3]);
  });

  it("adds a signal once, takes no text that is not an address, and says when it is full", async () => {
    const trend = await load();
    trend.show(["Q0", "Q0", "abc"]);
    expect(trend.signals).toEqual(["Q0"]);
    trend.show(Array.from({ length: 20 }, (_, i) => `M${i}`));
    expect(trend.signals).toHaveLength(16);
    expect(trend.error).toContain("16");
  });

  it("does not mix in samples of another recording", async () => {
    const trend = await load();
    trend.show(["Q0"]);
    await vi.waitFor(() => expect(trend.samples.values).toHaveLength(1));
    backend.answers = [{ ...part(1, false, [0], [[1]]), id: 99 }];
    await trend.collect();
    expect(trend.samples.ms).toEqual([]);
    expect(trend.error).toContain("inne okno");
  });
});
