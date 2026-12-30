import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { Scope } from "../model/operands";
import { callOf, funOf, functionsFor, meant, standing } from "./functions";
import { lint } from "./lint";
import { hintAt, isWhole, rowsFor, wordAt } from "./suggest";

const scope: Scope = {
  local: [{ name: "start", type: "Bool" }, { name: "count", type: "Int" }, { name: "MOST", type: "Int" }, { name: "list", type: "Array[0..3] of Int" }, { name: "inst", type: '"Motor"' }],
  tags: [],
  data: ["Line"],
  blocks: ["Motor"],
  inside: () => [{ name: "packed", type: "Int" }, { name: "progress", type: "Real" }],
  params: (name) => (name === "Motor" ? [{ name: "on", type: "Bool" }, { name: "speed", type: "Int" }] : undefined),
};
const hard = (text: string) => lint(text, "SCL", scope).filter((f) => !f.mild).map((f) => f.text);
const mild = (text: string) => lint(text, "SCL", scope).filter((f) => f.mild).map((f) => f.text);
const rows = (text: string) => {
  const word = wordAt(text, text.length);
  return rowsFor(word, text.slice(text.lastIndexOf("\n") + 1, text.length - word.length), "SCL", scope, []);
};

describe("functions in SCL", () => {
  it("that do not exist are an error, with the one that was meant", () => {
    expect(hard('"Line".packed := RealToIngfgft("Line".progress);')).toEqual(["Nie ma funkcji RealToIngfgft. Może chodziło o REAL_TO_INT?"]);
    expect(hard("#count := qqqqqwwwww(1);")).toEqual(["Nie ma funkcji qqqqqwwwww"]);
    expect(hard("dowolne(#count);")[0]).toContain("Nie ma funkcji dowolne");
    expect(mild("#start := IS_ARRAY(#list);")).toEqual(["Symulator nie wykonuje funkcji IS_ARRAY"]);
  });
  it("that exist need their parameters", () => {
    expect(hard("#count := LIMIT(MN := 0, IN := #count);")).toEqual(["LIMIT: brakuje parametru MX"]);
    expect(hard("#count := LIMIT(0, #count);")).toEqual(["LIMIT: brakuje parametru MX"]);
    expect(hard("#count := ABS();")).toEqual(["ABS: brakuje parametru IN"]);
    expect(hard("#count := ABS(1, 2);")).toEqual(["ABS: za dużo parametrów, potrzeba 1"]);
    expect(hard("#count := MAX(IN1 := 1, IN2 := ABS(#count), IN3 := MIN(1, 2));")).toEqual([]);
    expect(hard("#count := real_to_int(\"Line\".progress * (1.0 + 2.0));")).toEqual([]);
  });
  it("tell the type that they give", () => {
    expect(mild("#count := INT_TO_REAL(#count);")[0]).toContain("REAL do Int");
    expect(mild('#count := REAL_TO_INT("Line".progress);')).toEqual([]);
  });
  it("are the ones that the simulator has", () => {
    const source = readFileSync("src-tauri/src/s7/lib/worked.rs", "utf8") + readFileSync("src-tauri/src/s7/lib.rs", "utf8").split("struct Args")[0]!;
    const named = [...source.matchAll(/^\s+((?:"[A-Z][A-Z0-9_]+"(?: \| )?)+)(?: =>|,$)/gm)].flatMap((m) => [...m[1]!.matchAll(/"([^"]+)"/g)].map((x) => x[1]!));
    expect(named.length).toBeGreaterThan(130);
    // These stand in the source as types and not as functions.
    const types = ["DTL", "BCD16", "BCD32"];
    expect(named.filter((n) => !types.includes(n) && standing(n) !== "runs")).toEqual([]);
  });
});

describe("what is no code", () => {
  it("is an error", () => {
    expect(hard("#count := bzdura;")).toEqual(["Nieznana nazwa bzdura. Zmienna potrzebuje # albo cudzysłowu"]);
    expect(hard("#count := 1 #start := TRUE;")).toEqual(["Przed #start brakuje średnika albo znaku działania"]);
    expect(hard("#count := ;")).toEqual(["Po := brakuje wartości"]);
    expect(hard("#count = 1;")).toEqual(["Do przypisania służy :=, a = porównuje"]);
    expect(hard("#count;")).toEqual(["Sama nazwa #count nic nie robi"]);
  });
  it("is not said of good code", () => {
    expect(hard(`REGION Any name (you like) here
  #inst(on := #start, speed := MOST);
END_REGION
again: #count := #list[#list[1]] + MOST;
IF #count = 1 AND (#start = TRUE) THEN GOTO again; END_IF;
CASE #count OF
  MOST: #count := -1;
  1, 2..4: RETURN;
END_CASE;
#start := (#count > 2) OR NOT #start;`)).toEqual([]);
  });
});

describe("the list at the caret", () => {
  it("offers templates, words, functions and names from the first letter", () => {
    expect(rows("i").map((r) => r.kind)).toContain("snippet");
    expect(rows("IF")[0]).toMatchObject({ text: "IF", kind: "snippet" });
    expect(rows("#count := real").map((r) => r.text)).toContain("REAL_TO_INT");
    expect(rows("#count := RealToI")[0]).toMatchObject({ text: "REAL_TO_INT", body: "REAL_TO_INT(§)" });
    expect(rows("#count := lim")[0]).toMatchObject({ text: "LIMIT", body: "LIMIT(MN := §, IN :=, MX :=)" });
    expect(rows("#count := co").map((r) => r.text)).toContain("#count");
    expect(rows('"Line".').map((r) => r.text)).toEqual(['"Line".packed', '"Line".progress']);
  });
  it("comes also behind names in quotes, the most usual line there is", () => {
    const word = (text: string) => wordAt(text, text.length);
    expect(word('"Line".packed := lim')).toBe("lim");
    expect(rows('"Line".packed := lim')[0]).toMatchObject({ text: "LIMIT" });
    expect(rows('IF "Line".done AND "Line".').map((r) => r.text)).toEqual(['"Line".packed', '"Line".progress']);
    expect(word('"A" := "Lin')).toBe('"Lin');
    expect(word('"A" := "Line".pa')).toBe('"Line".pa');
    expect(word('"A" := "Line"."my v')).toBe('"Line"."my v');
    expect(word('"A" := #"my v')).toBe('#"my v');
    expect(word('"A" := #inst.list[2].')).toBe("#inst.list[2].");
    expect([word('"A" := '), word('"A" := #')]).toEqual(["", "#"]);
  });
  it("stays away from numbers, comments and texts", () => {
    for (const text of ["#count := 1", "// if", "#x := 'if", "(* if"]) expect(rows(text)).toEqual([]);
    expect(rows("#count := if").some((r) => r.kind === "snippet")).toBe(false);
  });
  it("lets Enter begin a new line after a whole word", () => {
    expect(["THEN", "#count", "LIMIT"].map((w) => isWhole(w, "SCL", scope))).toEqual([true, true, true]);
    expect(["TH", "#cou", "LIM"].map((w) => isWhole(w, "SCL", scope))).toEqual([false, false, false]);
  });
  it("tells the parameters of the call around it", () => {
    const at = (text: string) => hintAt(text, text.length, scope);
    expect(at("#count := LIMIT(MN := 0, ")).toMatchObject({ name: "LIMIT", params: ["MN", "IN", "MX"], now: 1 });
    expect(at("#count := LIMIT(MX := ")).toMatchObject({ now: 2 });
    expect(at("#count := LIMIT(ABS(1), 2, ")).toMatchObject({ name: "LIMIT", now: 2 });
    expect(at("#inst(on := TRUE, speed := ")).toMatchObject({ params: ["on: Bool", "speed: Int"], now: 1 });
    expect(at("#count := LIMIT(1, 2, 3)")).toBeNull();
    expect(at("#count := (1 + ")).toBeNull();
  });
  it("finds what was meant", () => {
    expect([meant("realtoint"), meant("LIMTI"), meant("zz")]).toEqual(["REAL_TO_INT", "LIMIT", ""]);
    expect(functionsFor("int_to")[0]!.name.startsWith("INT_TO_")).toBe(true);
    expect(callOf(funOf("RD_SYS_T")!)).toBe("RD_SYS_T(OUT => §)");
  });
});
