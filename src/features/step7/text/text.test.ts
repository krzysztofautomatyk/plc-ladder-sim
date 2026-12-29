import { callText } from "./callText";
import type { MirrorItem } from "../../../shared/types/mirror";
import { describe, expect, it } from "vitest";
import type { Scope } from "../model/operands";
import { offers, qualify, typeOf } from "../model/operands";
import { linesOf, pieces } from "./codeText";
import { lint } from "./lint";
import { deleteLines, duplicateLines, formatStl, indent, moveLines, newLine, outdent, renameLocal, toggleComment, type Sel } from "./textEdit";

const tag = (name: string, type: string, address: string) => ({ name, type, address, comment: "" });
const scope: Scope = {
  local: [{ name: "start", type: "Bool" }, { name: "count", type: "Int" }, { name: "timer", type: "TON_TIME" }, { name: "my speed", type: "Real" }, { name: "list", type: 'Array[0..3] of "Motor"' }],
  tags: [tag("Stop", "Bool", "%I0.1"), tag("Level", "Int", "%IW64")],
  data: ["Line"],
  blocks: ["B"],
  inside: (name) => ({ Line: [{ name: "speed", type: "Real" }, { name: "on", type: "Bool" }], Motor: [{ name: "run", type: "Bool" }] })[name],
};
/** `|` is the caret, two of them a selection. */
const sel = (text: string): Sel => {
  const from = text.indexOf("|");
  const to = text.lastIndexOf("|");
  return { text: text.replaceAll("|", ""), from, to: to === from ? from : to - 1 };
};
const show = ({ text, from, to }: Sel) => (from === to ? `${text.slice(0, from)}|${text.slice(from)}` : `${text.slice(0, from)}|${text.slice(from, to)}|${text.slice(to)}`);

describe("names", () => {
  it("are written in full", () => {
    expect(["start", "stop", "line.speed", "i0.0", "aw4", "MW10", "5", "t#5s", "true", "my speed", "other", "#x", "timer.q", ""].map((x) => qualify(x, scope))).toEqual([
      "#start", '"Stop"', '"Line".speed', "%I0.0", "%QW4", "%MW10", "5", "t#5s", "TRUE", '#"my speed"', '"other"', "#x", "#timer.q", "",
    ]);
  });
  it("are offered, those of the wanted type first", () => {
    expect(offers("s", "Bool", scope).map((o) => o.text).slice(0, 2)).toEqual(["#start", '"Stop"']);
    expect(offers('"Line".', "Real", scope).map((o) => o.text)).toEqual(['"Line".speed', '"Line".on']);
    expect(offers("timer.", "", scope).map((o) => o.text)).toContain("#timer.Q");
    expect(offers("list[1].", "", scope).map((o) => o.text)).toEqual(["#list[1].run"]);
    expect(offers("iw64", "", scope).map((o) => o.text)).toEqual(['"Level"']);
  });
  it("have a type", () => {
    expect(["#count", '"Line".speed', '"Level"', "#timer.ET", "3", "2.5", "T#1s", "#none"].map((x) => typeOf(x, scope))).toEqual(["Int", "Real", "Int", "Time", "Int", "Real", "Time", ""]);
  });
  it("are renamed in code and not in comments", () => {
    expect(renameLocal("#start := NOT #Start; // #start\n#starter := '#start';", "start", "go now")).toBe("#\"go now\" := NOT #\"go now\"; // #start\n#starter := '#start';");
  });
});

describe("colours", () => {
  it("know both languages", () => {
    expect(pieces("if #a then // x", "SCL").filter((p) => p.kind).map((p) => p.kind)).toEqual(["word", "local", "word", "comment"]);
    expect(pieces('M1:   A( \n      a "x"', "STL").filter((p) => p.kind).map((p) => [p.kind, p.text])).toEqual([["global", "M1:"], ["word", "A("], ["word", "a"], ["global", '"x"']]);
    expect(linesOf("(* a\nb *) #c", "SCL").map((l) => l.map((p) => p.kind))).toEqual([["comment"], ["comment", "", "local"]]);
  });
  it("lose no letter", () => {
    const text = `IF #a[1].b >= 16#FF THEN\n  "x".y := 'a$'b'; /* c\n d */ END_IF; "open`;
    for (const language of ["SCL", "STL"] as const) expect(pieces(text, language).map((p) => p.text).join("")).toBe(text);
  });
  it("are fast enough for a long block", () => {
    const text = 'IF #start AND "Line".on THEN #count := #count + 1; END_IF;\n'.repeat(5000);
    const begin = performance.now();
    linesOf(text, "SCL");
    expect(performance.now() - begin).toBeLessThan(400);
  });
});

describe("lines", () => {
  it("are indented, commented, moved and copied", () => {
    expect(show(indent(sel("|a\nb|\nc")))).toBe("|    a\n    b|\nc");
    expect(show(indent(sel("ab|c")))).toBe("ab  |c");
    expect(show(outdent(sel("      a|b")))).toBe("  a|b");
    expect(show(toggleComment(sel("|  a\n\n    b|")))).toBe("|  // a\n\n  //   b|");
    expect(show(toggleComment(sel("|  // a\n  //   b|")))).toBe("|  a\n    b|");
    expect(show(moveLines(sel("a\nb|\nc"), -1))).toBe("b|\na\nc");
    expect(show(moveLines(sel("a\nb|\nc"), 1))).toBe("a\nc\nb|");
    expect(show(duplicateLines(sel("a|\nb"), 1))).toBe("a\na|\nb");
    expect(show(deleteLines(sel("a\nb|\nc")))).toBe("a\n|c");
  });
  it("go on where the code goes on", () => {
    expect(show(newLine(sel("IF #a THEN|"), "SCL", scope))).toBe("IF #a THEN\n    |\nEND_IF;");
    expect(show(newLine(sel("IF #a THEN|\n    ;\nEND_IF;"), "SCL", scope))).toBe("IF #a THEN\n    |\n    ;\nEND_IF;");
    expect(show(newLine(sel("IF #a THEN\n    ;\n    ELSE|\nEND_IF;"), "SCL", scope))).toBe("IF #a THEN\n    ;\nELSE\n    |\nEND_IF;");
    expect(show(newLine(sel("  #a := 1;|"), "SCL", scope))).toBe("  #a := 1;\n  |");
    expect(show(newLine(sel("a start|"), "STL", scope))).toBe("        A      #start\n        |");
  });
  it("of STL stand in columns, also when it is done twice", () => {
    const lines = ["m1: a stop // here", "l 5", "t line.speed", "ju m1", "=   \"x y\"", "whatever 5", "// only", "  in := start,", "call \"B\""];
    const once = lines.map((l) => formatStl(l, scope));
    expect(once).toEqual([
      'm1:     A      "Stop"                   // here', "        L      5", '        T      "Line".speed', "        JU     m1", '        =      "x y"', "whatever 5", "// only", "               in := #start", '        CALL   "B"',
    ]);
    expect(once.map((l) => formatStl(l, scope))).toEqual(once);
  });
});

describe("the check", () => {
  const said = (text: string, language: "SCL" | "STL" = "SCL") => lint(text, language, scope).map((f) => `${f.line}: ${f.text}`);
  it("has nothing against good SCL", () => {
    expect(said(`REGION Any name you like
  IF #start AND NOT "Stop" THEN
    #count += 1; // it's fine
  ELSIF #count > 5 THEN ;
  ELSE
    "Line".speed := LIMIT(MN := 0.0, IN := #"my speed", MX := 10.0);
  END_IF;
END_REGION
CASE #count OF
  1, 2: #timer(IN := #start, PT := T#5s);
  3..5: ;
  ELSE ;
END_CASE;
FOR #count := 1 TO 3 DO CONTINUE; END_FOR;
REPEAT #count := 1; UNTIL TRUE END_REPEAT;`)).toEqual([]);
  });
  it("finds what is open, crossed or missing", () => {
    expect(said("IF #start THEN\n#count := 1;")).toEqual(["1: IF nie ma końca: brakuje END_IF"]);
    expect(said("IF #start\n#count := 1;\nEND_IF;")).toEqual(["1: Po IF brakuje THEN"]);
    expect(said("END_IF;")).toEqual(["1: END_IF nie ma początku"]);
    expect(said("#count := (1 + 2;")).toEqual(["1: Nawias bez pary"]);
    expect(said("IF TRUE THEN ; END_IF\n#count := 1;")).toEqual(["1: Po END_IF brakuje średnika"]);
    expect(said("count := 1;")).toEqual(["1: Brakuje # albo cudzysłowu przy nazwie count"]);
    expect(said("#none := 'abc;")).toEqual(["1: W interfejsie nie ma #none", "1: Tekst w cudzysłowie nie ma końca"]);
  });
  it("reads STL line by line", () => {
    expect(said('M1:   A     #start\n      =     "Stop"\n      L     5\n      +I\n      JU    M1\n      CALL  "B"\n      in := 5\n', "STL")).toEqual([]);
    expect(said("      XY    #start\n      A\n      SET   #start\n      JU    no\n      A(\n      A     start", "STL")).toEqual([
      "1: Nieznana instrukcja XY", "2: Po A brakuje zmiennej", "3: Po SET nic nie stoi", "4: W tej sieci nie ma etykiety no", "5: Nawias bez pary", "6: Brakuje # albo cudzysłowu przy nazwie start",
    ]);
  });
});

describe("the call of a block", () => {
  const member = (name: string, type: string) => ({ name, type });
  const item = (kind: string, sections: [string, ReturnType<typeof member>[]][]) =>
    ({ id: 1, kind: "block", name: "Motor", group: "", class: kind, number: 1, body: { sections: sections.map(([name, members]) => ({ name, members })) } }) as unknown as MirrorItem;
  const FB = item("FB", [["Input", [member("on", "Bool")]], ["Output", [member("speed", "Int")]], ["Return", [member("Ret_Val", "Void")]]]);

  it("has all parameters in SCL and STL", () => {
    expect(callText(FB, '"Motor_DB"', "SCL")).toBe('"Motor_DB"(on := §_bool_,\n    speed => _int_);');
    expect(callText(FB, '"Motor_DB"', "STL")).toBe('CALL "Motor" , "Motor_DB"\n     on := §_bool_\n     speed := _int_');
  });
  it("gives the result of a function to a variable", () => {
    expect(callText(item("FC", [["Input", [member("x", "Real")]], ["Return", [member("Ret_Val", "Real")]]]), "", "SCL")).toBe('§ := "Motor"(x := _real_);');
  });
});
