import { describe, expect, it } from "vitest";
import { count, parsePlan } from "./plant";

const text = (more: object) => JSON.stringify({ name: "Line", ...more });

describe("description of a plant", () => {
  it("keeps what the simulator needs to start", () => {
    const read = parsePlan(text({
      initial: [{ to: "%I0.0", value: "1" }],
      start: [{ to: "%I0.1", at: 500, hold: 300 }],
      links: [{ to: "%I1.0", when: "%Q0.0", start: "%Q0.1", edge: "rise" }],
      carriers: [{ name: "1", track: "A", at: 0, kind: "B" }],
    }));
    if ("error" in read) throw new Error(read.error);
    expect(read.plan.start?.[0]?.hold).toBe(300);
    expect(read.plan.links?.[0]?.edge).toBe("rise");
    expect(read.plan.spacing).toBe(1);
    expect(count(read.plan)).toBe("0 napędów, 0 torów, 1 wózków, 1 powiązań");
  });

  it("says what is wrong", () => {
    const wrong = (t: string) => {
      const read = parsePlan(t);
      return "error" in read ? read.error : "";
    };
    expect(wrong("{")).toContain("JSON");
    expect(wrong("[]")).toContain("obiektem");
    expect(wrong(text({ start: {} }))).toContain("start");
    expect(wrong(text({ tracks: [{ name: "A" }, { name: "A" }] }))).toContain("„A”");
  });
});
