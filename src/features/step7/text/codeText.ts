/** SCL and STL cut into pieces with a kind each, for the colours and for the check while one types. */
import { SCL_WORDS, STL } from "./words";

export interface Piece {
  text: string;
  kind: "" | "word" | "comment" | "text" | "number" | "local" | "global" | "bad";
}
export type Code = "SCL" | "STL";

/** A name, and what follows it: members, elements and slices. */
const NAME = '(?:"[^"\\n]*"|[\\p{L}_][\\p{L}\\d_]*)';
const REST = `(?:\\.(?:${NAME}|%\\w+)|\\[(?:[^[\\]\\n]|\\[[^[\\]\\n]*\\])*\\])*`;
const COMMON = [
  "(?<text>'(?:[^'$\\n]|\\$.)*')",
  `(?<local>#${NAME}${REST})`,
  `(?<global>"[^"\\n]*"${REST}|%(?:[IQM][BWD]?\\d+(?:\\.\\d+)?(?::P)?|DB\\d+\\.DB[XBWD]\\d+(?:\\.\\d+)?))`,
];
const NUMBER = "(?<number>\\b(?:[A-Za-z_]\\w*#[\\w.:+-]+|\\d[\\w.#]*))";
const OPEN = `(?<bad>["'][^\\n]*)`;
const RULES: Record<Code, RegExp> = {
  SCL: new RegExp(["(?<comment>\\/\\/[^\\n]*|\\(\\*[\\s\\S]*?(?:\\*\\)|$)|\\/\\*[\\s\\S]*?(?:\\*\\/|$))", ...COMMON, NUMBER, "(?<word>\\b[A-Za-z_]\\w*\\b)", OPEN].join("|"), "gu"),
  STL: new RegExp(["(?<comment>\\/\\/[^\\n]*)", ...COMMON, NUMBER, OPEN].join("|"), "gu"),
};
const WORDS = new Set(SCL_WORDS);
/** Label and instruction at the beginning of a line of STL. */
export const STL_LINE = /^(\s*)(?:([\p{L}\d_]+)(:)(?!=)(\s*))?((?:[^\s"#%'/]|\/(?!\/))+\(?)?/u;

export function pieces(text: string, language: Code = "SCL"): Piece[] {
  if (language === "STL") {
    const lines = text.split("\n");
    return lines.flatMap((line, i): Piece[] => [...stlLine(line), ...(i < lines.length - 1 ? [{ text: "\n", kind: "" as const }] : [])]);
  }
  return cut(text, "SCL");
}

function stlLine(line: string): Piece[] {
  const m = STL_LINE.exec(line);
  const op = m?.[5] ?? "";
  if (!m || !STL().has(op.toUpperCase())) return cut(line, "STL");
  const label = m[2] ? [{ text: `${m[2]}${m[3]}`, kind: "global" as const }, { text: m[4]!, kind: "" as const }] : [];
  return [{ text: m[1]!, kind: "" as const }, ...label, { text: op, kind: "word" as const }, ...cut(line.slice(m[0].length), "STL")].filter((p) => p.text);
}

function cut(text: string, language: Code): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const m of text.matchAll(RULES[language])) {
    let kind = Object.entries(m.groups!).find(([, v]) => v !== undefined)![0] as Piece["kind"];
    if (kind === "word" && !WORDS.has(m[0].toUpperCase())) kind = "";
    if (!kind) continue;
    if (m.index > at) out.push({ text: text.slice(at, m.index), kind: "" });
    out.push({ text: m[0], kind });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ text: text.slice(at), kind: "" });
  return out;
}

/** The same in lines, so that only those in sight are drawn. */
export function linesOf(text: string, language: Code): Piece[][] {
  const out: Piece[][] = [[]];
  for (const p of pieces(text, language)) {
    for (const [i, part] of p.text.split("\n").entries()) {
      if (i) out.push([]);
      if (part) out.at(-1)!.push({ text: part, kind: p.kind });
    }
  }
  return out;
}

/** The variable at a column of a line, up to the member that is there: on `b` of `#a.b.c` it is `#a.b`. */
export function operandAt(line: Piece[], column: number): { name: string; from: number } | null {
  let at = 0;
  for (const p of line) {
    const end = at + p.text.length;
    if (column >= at && column < end + (line.at(-1) === p ? 1 : 0)) {
      if (p.kind !== "local" && p.kind !== "global") return null;
      const rest = /^[^.[]*/.exec(p.text.slice(Math.floor(column) - at))![0].length;
      // A dot in quotes or a bracket is part of a name; then all of it is meant.
      const name = /"[^"]*[.[]|\[|%/.test(p.text) ? p.text : p.text.slice(0, Math.floor(column) - at + rest);
      return { name, from: at };
    }
    at = end;
  }
  return null;
}
