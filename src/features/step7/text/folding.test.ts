import { describe, expect, it } from "vitest";
import type { Scope } from "../model/operands";
import { fold, lineNumbers, opened, ranges, signIn, toView, unfold, unfolded } from "./fold";
import { lint } from "./lint";
import { misfit } from "./types";

const TEXT = ["REGION One", "  IF #a THEN // IF in a comment", "    #b := 1;", "  END_IF;", "END_REGION", "IF #a THEN #b := 2; END_IF;", "#b := 3;"].join("\n");

describe("folding", () => {
  it("finds blocks over several lines, not the ones in a comment or in one line", () => {
    expect(ranges(TEXT)).toEqual([{ first: 0, last: 4 }, { first: 1, last: 3 }]);
  });

  it("hides and gives back the same text, also one inside another", () => {
    const inner = fold(TEXT, ranges(TEXT)[1]!, new Map());
    expect(inner.view.split("\n")).toHaveLength(5);
    const outer = fold(inner.view, ranges(inner.view)[0]!, inner.folds);
    expect(outer.view.split("\n")).toHaveLength(3);
    expect(unfolded(outer.view, outer.folds)).toBe(TEXT);
    expect(lineNumbers(outer.view, outer.folds)).toEqual([1, 6, 7]);
    const back = unfold(outer.view, signIn(outer.view.split("\n")[0]!, outer.folds), outer.folds);
    expect(back.view).toBe(inner.view);
    expect(unfold(back.view, signIn(back.view, back.folds), back.folds)).toEqual({ view: TEXT, folds: new Map() });
  });

  it("keeps what is typed around it, and lets a deleted line take its part along", () => {
    const { view, folds } = fold(TEXT, ranges(TEXT)[0]!, new Map());
    expect(unfolded(`#x := 0;\n${view}`, folds)).toBe(`#x := 0;\n${TEXT}`);
    expect(unfolded(view.split("\n").slice(1).join("\n"), folds)).toBe(TEXT.split("\n").slice(5).join("\n"));
  });

  it("leaves a sign of the program itself alone, and gives a copy of a folded part back as well", () => {
    const odd = `// \ue000\n${TEXT}`;
    const { view, folds } = fold(odd, ranges(odd)[0]!, new Map());
    expect(unfolded(view, folds)).toBe(odd);
    const sign = signIn(view, folds);
    expect(unfold(`${view}\n${sign}`, sign, folds).view).toBe(`${odd}\n${unfolded(sign, folds)}`);
  });

  it("opens what a command for whole lines would leave out", () => {
    const { view, folds } = fold(TEXT, ranges(TEXT)[0]!, new Map());
    const all = opened(view, 2, 2, folds);
    expect(all.view).toBe(TEXT);
    expect(TEXT.slice(all.from, all.to).split("\n")).toHaveLength(5);
    expect(opened(view, view.length, view.length, folds).view).toBe(view);
  });

  it("knows where a place of the whole text is", () => {
    const { view, folds } = fold(TEXT, ranges(TEXT)[0]!, new Map());
    const at = toView(view, folds);
    expect(at(3)).toBe(3);
    expect(view[at(TEXT.indexOf("#b := 1"))]).toBe(signIn(view, folds));
    expect(view.slice(at(TEXT.indexOf("#b := 3")))).toBe("#b := 3;");
  });
});

describe("types", () => {
  const scope: Scope = {
    local: [
      { name: "i", type: "Int" },
      { name: "d", type: "DInt" },
      { name: "r", type: "Real" },
      { name: "b", type: "Bool" },
      { name: "w", type: "Word" },
      { name: "motor", type: '"Motor"' },
    ],
    tags: [],
    data: ["Motor_DB"],
    blocks: ["Motor", "Sum"],
    inside: () => undefined,
    params: (name) => (["Motor", "Motor_DB", "Sum"].includes(name) ? [{ name: "Speed", type: "Real" }, { name: "Count", type: "Int" }, { name: "Run", type: "Bool" }] : undefined),
  };
  const said = (text: string) => lint(text, "SCL", scope).map((f) => f.text);

  it("know what loses something", () => {
    expect([misfit("Real", "Int"), misfit("LReal", "Real"), misfit("DInt", "Int"), misfit("Bool", "Int")]).toEqual(["fraction", "range", "range", "kind"]);
    for (const [a, b] of [["Int", "DInt"], ["Int", "Real"], ["USInt", "Int"], ["Word", "Int"], ["UInt", "Int"], ["int", "INT"], ["Struct", "Int"]] as const) expect(misfit(a, b), `${a} ${b}`).toBeNull();
  });

  it("are checked in assignments", () => {
    for (const good of ["#d := #i;", "#r := #i * 2 + 1.5;", "#b := #r > 3.0;", "#i := REAL_TO_INT(#r);", "#i := -32768;", "#w := #i;", "#i := #i + 1;", "#b := #b AND NOT #b;"]) expect(said(good), good).toEqual([]);
    expect(said("#i := #r;")[0]).toMatch(/^Real do Int: ułamek.*REAL_TO_INT$/);
    expect(said("#i := #i + #d;")[0]).toMatch(/^DInt do Int/);
    expect(said("#i := 40000;")).toEqual(["40000 nie mieści się w Int"]);
    expect(said("#b := #i;")).toEqual(["Int nie pasuje do Bool"]);
    expect(said("#i := #i > 3;")).toEqual(["Bool nie pasuje do Int"]);
  });

  it("are checked in calls of blocks", () => {
    expect(said('"Motor_DB"(EN := #b, Speed := #i, Run => #b, ENO => #b);')).toEqual([]);
    expect(said('"Motor_DB"(Count := #r, Run => #i);')).toHaveLength(2);
    expect(said("#motor(Count := 70000, Sped := 1);")).toEqual(["70000 nie mieści się w Int", "#motor nie ma parametru Sped"]);
    expect(said('"Unknown"(X := 1);')).toHaveLength(1);
  });
});
