import { describe, expect, it } from "vitest";
import {
  CLIENT_NAME_RULE,
  numberRule,
  VERSION_RULE,
  wholeNumber,
  type TypingRule,
} from "./typingRules";

/** The text after typing `keys` one by one at the end of an empty field. */
function typed(rule: TypingRule, keys: string): string {
  let text = "";
  for (const raw of keys) {
    const key = rule.clean?.(raw) ?? raw;
    const start = /\d/.test(key) && rule.zero?.test(text) ? text.replace(/0+$/, "") : text;
    if (rule.accepts(start + key, start + key)) text = start + key;
  }
  return text;
}

describe("typing a whole number", () => {
  it.each<[number, number, string, string]>([
    [0, 65535, "65535", "65535"],
    [0, 65535, "65536", "6553"],
    [0, 65535, "abc12x", "12"],
    [0, 65535, "-1.5e3", "153"],
    [0, 65535, "05", "5"],
    [0, 65535, "0", "0"],
    [1, 65535, "0", ""],
    [5, 100, "101", "10"],
    [0, 0, "7", ""],
  ])("%i to %i: %s gives %s", (min, max, keys, result) => {
    expect(typed(numberRule(min, max), keys)).toBe(result);
  });

  it("does not let a digit in where it makes the number too big", () => {
    expect(numberRule(0, 100).accepts("910", "9")).toBe(false);
  });

  it("knows an unfinished number from a finished one", () => {
    expect(wholeNumber("4", 5, 100)).toBeNull();
    expect(wholeNumber("", 0, 100)).toBeNull();
    expect(wholeNumber("40", 5, 100)).toBe(40);
  });
});

describe("typing a version and a client name", () => {
  it("takes numbers with single dots", () => {
    expect(typed(VERSION_RULE, "v1..2.a3")).toBe("1.2.3");
    expect(typed(VERSION_RULE, "1.2.3.4.5")).toBe("1.2.3.45");
  });

  it("lets a person mend an old version in the middle", () => {
    expect(VERSION_RULE.accepts("1.0.1-beta", "1.0.1")).toBe(true);
    expect(VERSION_RULE.accepts("1.0.x-beta", "1.0.x")).toBe(false);
  });

  it("writes a client name in small letters and leaves the rest out", () => {
    expect(typed(CLIENT_NAME_RULE, "Claude Łab_1!")).toBe("claudeab_1");
  });
});
