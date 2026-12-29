import { describe, expect, it } from "vitest";
import { SaveQueue } from "./saveQueue";

describe("save queue", () => {
  it("never saves twice at once and ends with the newest state", async () => {
    let state = 0;
    let open = 0;
    const saved: number[] = [];
    const queue = new SaveQueue(async () => {
      const mine = state;
      expect(++open).toBe(1);
      // The first one takes the longest.
      await new Promise((r) => setTimeout(r, saved.length ? 0 : 20));
      saved.push(mine);
      open -= 1;
      return mine;
    });
    const all: Promise<number>[] = [];
    for (state = 1; state <= 5; state++) all.push(queue.run());
    state = 5;
    expect(await Promise.all(all)).toEqual([1, 5, 5, 5, 5]);
    expect(saved).toEqual([1, 5]);
    // Whoever saves again right after the answer does not meet another save.
    state = 6;
    const more = queue.run().then(() => queue.run());
    void queue.run();
    await more;
    expect(saved.at(-1)).toBe(6);
  });

  it("goes on after a save that has failed", async () => {
    let fail = true;
    const queue = new SaveQueue(async () => {
      if (fail) throw new Error("disk");
      return "ok";
    });
    const first = queue.run();
    const second = queue.run();
    fail = false;
    await expect(first).rejects.toThrow("disk");
    expect(await second).toBe("ok");
    expect(await queue.run()).toBe("ok");
  });
});
