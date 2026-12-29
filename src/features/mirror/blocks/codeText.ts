/** Pieces of SCL and STL with their colour. */
export interface Piece {
  text: string;
  kind: "" | "word" | "comment" | "text" | "number" | "local" | "global";
}

const SCL =
  "IF|THEN|ELSE|ELSIF|END_IF|CASE|OF|END_CASE|FOR|TO|BY|DO|END_FOR|WHILE|END_WHILE|REPEAT|UNTIL|END_REPEAT|CONTINUE|EXIT|RETURN|GOTO|REGION|END_REGION|AND|OR|XOR|NOT|MOD|DIV|TRUE|FALSE";
/** A name, and what follows it: members, elements and slices. */
const NAME = '(?:"[^"\\n]*"|[\\p{L}_][\\p{L}\\d_]*)';
const REST = `(?:\\.(?:${NAME}|%\\w+)|\\[[^\\]\\n]*\\])*`;
const RULE = new RegExp(
  [
    "(?<comment>\\/\\/[^\\n]*|\\(\\*[\\s\\S]*?\\*\\))",
    "(?<text>'[^'\\n]*')",
    `(?<local>#${NAME}${REST})`,
    `(?<global>"[^"\\n]*"${REST})`,
    `(?<word>\\b(?:${SCL})\\b)`,
    "(?<number>\\b(?:[A-Z_]+#[\\w.:#-]+|\\d[\\w.#]*))",
  ].join("|"),
  "gu",
);

export function pieces(text: string): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const m of text.matchAll(RULE)) {
    if (m.index > at) out.push({ text: text.slice(at, m.index), kind: "" });
    const kind = Object.entries(m.groups!).find(([, v]) => v !== undefined)![0] as Piece["kind"];
    out.push({ text: m[0], kind });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ text: text.slice(at), kind: "" });
  return out;
}
