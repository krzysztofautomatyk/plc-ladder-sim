import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { paced, within } from "./steps";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

describe("a value that slides", () => {
  it("stays in its range", () => {
    expect([within(-5, 0, 100), within(105, 0, 100), within(41.6, 0, 100)]).toEqual([0, 100, 42]);
  });
  it("is written now and then, and its last value always", () => {
    const sent: number[] = [];
    const slide = paced((n) => sent.push(n), 200);
    for (let n = 1; n <= 10; n++) {
      slide.push(n);
      vi.advanceTimersByTime(50);
    }
    expect(sent.length).toBeLessThanOrEqual(4);
    expect(sent[0]).toBe(1);
    vi.advanceTimersByTime(400);
    expect(sent.at(-1)).toBe(10);
    slide.push(11);
    slide.push(12);
    slide.flush();
    expect(sent.at(-1)).toBe(12);
    const before = sent.length;
    vi.advanceTimersByTime(1000);
    expect(sent).toHaveLength(before);
  });
});
