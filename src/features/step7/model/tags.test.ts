import { describe, expect, it } from "vitest";
import type { MirrorTag } from "../../../shared/types/mirror";
import { nextTag, tagMistakes, tidyAddress } from "./tags";

const tag = (name: string, type: string, address: string, more: Partial<MirrorTag> = {}): MirrorTag => ({ name, type, address, comment: "", ...more });
const good = (...tags: MirrorTag[]) => tagMistakes(tags, new Set()).map((x) => !x);

describe("tags that are written", () => {
  it("have an address that fits the type", () => {
    expect(good(tag("a", "Bool", "%I0.7"), tag("b", "Int", "%QW4"), tag("c", "Real", "%MD10"), tag("d", "Timer", "%T5"), tag("e", '"Udt"', "%I10.0"))).toEqual([true, true, true, true, true]);
    expect(good(tag("a", "Bool", "%I0.8"), tag("b", "Int", "%QD4"), tag("c", "Real", "%M1.0"), tag("d", "Int", "%T5"), tag("e", "Bool", ""), tag("f", "Bool", "%IW3.1"))).toEqual(Array(6).fill(false));
  });
  it("have one name each in the whole CPU", () => {
    expect(good(tag("a", "Bool", "%I0.0"), tag("A", "Bool", "%I0.1"), tag("", "Bool", "%I0.2"), tag('x"', "Bool", "%I0.3"))).toEqual([false, false, false, false]);
    expect(tagMistakes([tag("Start", "Bool", "%I0.0")], new Set(["start"]))[0]).toContain("Start");
  });
  it("may be constants without an address", () => {
    expect(good(tag("Pi", "Real", "3.14", { constant: true }))).toEqual([true]);
  });
  it("take addresses as they are typed", () => {
    expect(["i0.0", " %e1.2", "aw4", "%MD 10", ""].map(tidyAddress)).toEqual(["%I0.0", "%I1.2", "%QW4", "%MD10", ""]);
  });
  it("go on behind the last one", () => {
    expect(nextTag([tag("Tag_1", "Bool", "%I0.7")])).toMatchObject({ name: "Tag_2", type: "Bool", address: "%I1.0" });
    expect(nextTag([tag("x", "Int", "%IW4")])).toMatchObject({ name: "Tag_1", type: "Int", address: "%IW6" });
    expect(nextTag([])).toMatchObject({ address: "%M0.0" });
  });
});
