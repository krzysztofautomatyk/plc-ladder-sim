import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { faultWords } from "./faults";

describe("errors with a code", () => {
  it("get their values", () => {
    expect(faultWords({ code: "OUT_OF_RANGE", params: { area: "coil", index: "9999" } })).toBe("Adres poza pamięcią: coil 9999");
    expect(faultWords({ code: "NOBODY" })).toBeNull();
    expect(faultWords(undefined)).toBeNull();
  });

  it("have words for every code of the backend, and a value for every hole", () => {
    const sources = ["plc/compiler.rs", "plc/engine/errors.rs", "plc/memory.rs"].map((f) => readFileSync(`src-tauri/src/${f}`, "utf8")).join("");
    const codes = [...sources.matchAll(/Fault::new\(\s*"(\w+)",\s*\[([^]*?)\],?\s*\)/g)];
    expect(codes.length).toBe(15);
    for (const [, code, params] of codes) {
      const given = Object.fromEntries([...params!.matchAll(/\("(\w+)",|area\(a\)/g)].map(([, name]) => [name ?? "area", "x"]));
      expect(faultWords({ code: code!, params: given }), code).toMatch(/^[^{}]+$/);
    }
  });
});
