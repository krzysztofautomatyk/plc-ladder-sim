/**
 * Folded parts of a text. The field has only what is seen: a folded part is one sign of the private area of Unicode
 * behind the line that opens it. What stands behind the sign is kept here and is put back in for everything else.
 */
import { pieces } from "./codeText";

/** The sign and the text that it stands for. */
export type Folds = ReadonlyMap<string, string>;

const FIRST = 0xe000;
const MOST = 0x1000;
const SIGN = /[\ue000-\uefff]/;
const PAIRS: Record<string, string> = { REGION: "END_REGION", IF: "END_IF", FOR: "END_FOR", WHILE: "END_WHILE", REPEAT: "END_REPEAT", CASE: "END_CASE" };

/** The whole text again. A folded part can have others in it. */
export function unfolded(view: string, folds: Folds): string {
  if (!folds.size || !SIGN.test(view)) return view;
  // A sign that stands in the program itself is not one of these.
  return view.replace(/[\ue000-\uefff]/g, (sign) => (folds.has(sign) ? unfolded(folds.get(sign)!, folds) : sign));
}

export interface Range {
  /** Lines, from 0: the one that opens it and the one with its end. */
  first: number;
  last: number;
}

/** What can be folded in a text as it is seen. A block in one line is nothing to fold. */
export function ranges(view: string): Range[] {
  const out: Range[] = [];
  const open: { word: string; line: number }[] = [];
  let line = 0;
  for (const p of pieces(view, "SCL")) {
    if (p.kind === "word") {
      const word = p.text.toUpperCase();
      if (word in PAIRS) open.push({ word, line });
      else if (word.startsWith("END_")) {
        const at = open.findLastIndex((o) => PAIRS[o.word] === word);
        if (at >= 0) {
          const [from] = open.splice(at);
          if (line > from!.line) out.push({ first: from!.line, last: line });
        }
      }
    }
    line += p.text.split("\n").length - 1;
  }
  return out.sort((a, b) => a.first - b.first || b.last - a.last);
}

/** Folds from the end of the opening line to the end of the last one. */
export function fold(view: string, range: Range, folds: Folds): { view: string; folds: Folds } {
  const lines = view.split("\n");
  const hidden = `\n${lines.slice(range.first + 1, range.last + 1).join("\n")}`;
  const whole = unfolded(view, folds);
  let code = FIRST;
  while ((folds.has(String.fromCharCode(code)) || whole.includes(String.fromCharCode(code))) && code < FIRST + MOST) code += 1;
  if (code === FIRST + MOST) return { view, folds };
  const sign = String.fromCharCode(code);
  return {
    view: [...lines.slice(0, range.first), lines[range.first]! + sign, ...lines.slice(range.last + 1)].join("\n"),
    folds: new Map([...folds, [sign, hidden]]),
  };
}

/** The sign of a folded part in a line, or nothing. */
export const signIn = (line: string, folds: Folds): string => [...line].find((c) => folds.has(c)) ?? "";

export function unfold(view: string, sign: string, folds: Folds): { view: string; folds: Folds } {
  if (!folds.has(sign)) return { view, folds };
  const rest = new Map(folds);
  rest.delete(sign);
  return { view: view.replaceAll(sign, () => folds.get(sign)!), folds: rest };
}

/** Opens what is folded in the lines that a selection touches, which then goes over all of it. */
export function opened(view: string, from: number, to: number, folds: Folds) {
  const start = view.lastIndexOf("\n", from - 1) + 1;
  const end = view.indexOf("\n", to) < 0 ? view.length : view.indexOf("\n", to);
  const part = view.slice(start, end);
  if (!signIn(part, folds)) return { view, folds, from, to };
  const whole = unfolded(part, folds);
  return { view: view.slice(0, start) + whole + view.slice(end), folds, from: start, to: start + whole.length };
}

/** Places of the whole text in the one that is seen. What is folded away stands at its sign. */
export function toView(view: string, folds: Folds): (at: number) => number {
  if (!folds.size) return (at) => at;
  const starts: { whole: number; seen: number; length: number }[] = [];
  let whole = 0;
  for (let seen = 0; seen < view.length; seen++) {
    const sign = view[seen]!;
    if (!folds.has(sign)) {
      whole += 1;
      continue;
    }
    const { length } = unfolded(sign, folds);
    starts.push({ whole, seen, length });
    whole += length;
  }
  return (at) => {
    let shift = 0;
    for (const s of starts) {
      if (at < s.whole) break;
      if (at < s.whole + s.length) return s.seen;
      shift += s.length - 1;
    }
    return at - shift;
  };
}

/** The numbers of the lines as they are in the whole text, from 1. */
export function lineNumbers(view: string, folds: Folds): number[] {
  let next = 1;
  return view.split("\n").map((line) => {
    const mine = next;
    next += unfolded(line, folds).split("\n").length;
    return mine;
  });
}
