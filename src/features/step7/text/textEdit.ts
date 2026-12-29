/** Edits of a text with a selection, all without side effects: indent, comment, move lines, columns of STL. */
import { qualify, type Scope } from "../model/operands";
import { STL_LINE, type Code } from "./codeText";
import { STL } from "./words";

export interface Sel {
  text: string;
  from: number;
  to: number;
}

const UNIT = "    ";
/** The lines that a selection touches; one that ends at the beginning of a line does not touch it. */
function touched({ text, from, to }: Sel): { start: number; end: number; lines: string[] } {
  const start = text.lastIndexOf("\n", from - 1) + 1;
  const last = to > from && text[to - 1] === "\n" ? to - 1 : to;
  const at = text.indexOf("\n", last);
  const end = at < 0 ? text.length : at;
  return { start, end, lines: text.slice(start, end).split("\n") };
}
function replaced(s: Sel, lines: string[]): Sel {
  const { start, end, lines: was } = touched(s);
  const now = lines.join("\n");
  const text = s.text.slice(0, start) + now + s.text.slice(end);
  if (s.from !== s.to) return { text, from: start, to: start + now.length };
  const caret = Math.max(start, s.from + (lines[0]!.length - was[0]!.length));
  return { text, from: caret, to: caret };
}
const write = (s: Sel, text: string): Sel => ({ text: s.text.slice(0, s.from) + text + s.text.slice(s.to), from: s.from + text.length, to: s.from + text.length });

export function indent(s: Sel): Sel {
  const { start, lines } = touched(s);
  if (s.from === s.to) return write(s, " ".repeat(UNIT.length - ((s.from - start) % UNIT.length)));
  return replaced(s, lines.map((l) => (l.trim() ? UNIT + l : l)));
}
export const outdent = (s: Sel): Sel => replaced(s, touched(s).lines.map((l) => l.replace(/^(?: {1,4}|\t)/, "")));

/** Turns the comment over, or only makes (`true`) or only takes it (`false`). */
export function toggleComment(s: Sel, wanted?: boolean): Sel {
  const { lines } = touched(s);
  const filled = lines.filter((l) => l.trim());
  if (!filled.length) return s;
  const all = filled.every((l) => /^\s*\/\//.test(l));
  if (wanted === true && all) return s;
  if (wanted === false || (wanted === undefined && all)) return replaced(s, lines.map((l) => l.replace(/^(\s*)\/\/ ?/, "$1")));
  const at = Math.min(...filled.map((l) => l.search(/\S/)));
  return replaced(s, lines.map((l) => (l.trim() ? `${l.slice(0, at)}// ${l.slice(at)}` : l)));
}

export function moveLines(s: Sel, by: -1 | 1): Sel {
  const { start, end } = touched(s);
  const block = s.text.slice(start, end);
  if (by < 0) {
    if (!start) return s;
    const above = s.text.lastIndexOf("\n", start - 2) + 1;
    const other = s.text.slice(above, start - 1);
    return { text: `${s.text.slice(0, above)}${block}\n${other}${s.text.slice(end)}`, from: s.from - other.length - 1, to: s.to - other.length - 1 };
  }
  if (end >= s.text.length) return s;
  const next = s.text.indexOf("\n", end + 1);
  const below = next < 0 ? s.text.length : next;
  const other = s.text.slice(end + 1, below);
  return { text: `${s.text.slice(0, start)}${other}\n${block}${s.text.slice(below)}`, from: s.from + other.length + 1, to: s.to + other.length + 1 };
}
export function duplicateLines(s: Sel, by: -1 | 1): Sel {
  const { start, end } = touched(s);
  const block = s.text.slice(start, end);
  const shift = by > 0 ? block.length + 1 : 0;
  return { text: `${s.text.slice(0, end)}\n${block}${s.text.slice(end)}`, from: s.from + shift, to: s.to + shift };
}
export function deleteLines(s: Sel): Sel {
  const { start, end } = touched(s);
  const text = s.text.slice(0, start) + s.text.slice(Math.min(s.text.length, end + 1));
  const caret = Math.min(start, text.length);
  return { text, from: caret, to: caret };
}

export const lineAt = (text: string, at: number) => text.slice(0, at).split("\n").length;
export function goToLine(text: string, line: number): { from: number; to: number } {
  const lines = text.split("\n");
  const n = Math.max(1, Math.min(line, lines.length));
  const from = lines.slice(0, n - 1).reduce((sum, l) => sum + l.length + 1, 0);
  return { from, to: from + lines[n - 1]!.length };
}

// -- STL -----------------------------------------------------------------------------

/** A line in the columns of TIA Portal: label, instruction, operand, comment. What is not known stays as it is. */
export function formatStl(line: string, scope: Scope): string {
  const comment = commentAt(line);
  const [code, note] = comment < 0 ? [line, ""] : [line.slice(0, comment), line.slice(comment)];
  if (!code.trim()) return line;
  const param = /^\s*("[^"]*"|[\p{L}_][\p{L}\d_]*)\s*:=\s*(.*?)\s*,?\s*$/u.exec(code);
  const tail = (text: string) => (note ? `${text.padEnd(39)} ${note}` : text);
  if (param) return tail(`${" ".repeat(15)}${param[1]!.replace(/"/g, "")} := ${qualify(param[2]!, scope)}`);
  const m = STL_LINE.exec(code.trimEnd());
  const op = (m?.[5] ?? "").toUpperCase();
  if (!m || !STL().has(op)) return line;
  const [arg] = STL().get(op)!;
  const rest = code.trimEnd().slice(m[0].length).trim();
  const bare = arg === "label" || arg === "call" || /^(P#|AR[12]|DB|DI|L[BWD]?\b|T\s?\d|C\s?\d|STW)/.test(rest);
  const operand = !rest || bare ? rest : qualify(rest, scope);
  return tail(`${(m[2] ? `${m[2]}:` : "").padEnd(7)} ${op.padEnd(6)} ${operand}`.trimEnd());
}
function commentAt(line: string): number {
  let quote = "";
  for (let i = 0; i < line.length; i++) {
    const c = line[i]!;
    if (quote) quote = c === quote ? "" : quote;
    else if (c === '"' || c === "'") quote = c;
    else if (c === "/" && line[i + 1] === "/") return i;
  }
  return -1;
}

// -- a new line ------------------------------------------------------------------------

const CLOSED: Record<string, string> = { IF: "END_IF;", CASE: "END_CASE;", FOR: "END_FOR;", WHILE: "END_WHILE;", REPEAT: "UNTIL  END_REPEAT;", REGION: "END_REGION" };
const strip = (text: string) => text.replace(/\/\/.*$/gm, "").replace(/\(\*[\s\S]*?\*\)|\/\*[\s\S]*?\*\/|'[^'\n]*'|"[^"\n]*"/g, "");
const count = (text: string, word: string) => (text.match(new RegExp(`\\b${word}\\b`, "gi")) ?? []).length;

/** Enter: the next line begins where the code goes on, and a block that was opened is closed. */
export function newLine(s: Sel, language: Code, scope: Scope): Sel {
  const start = s.text.lastIndexOf("\n", s.from - 1) + 1;
  const left = s.text.slice(start, s.from);
  if (language === "STL") {
    const line = formatStl(left, scope);
    const call = /^\s{15}\S/.test(line) || /^\s*(?:\S+:\s*)?CALL\b/.test(line);
    const text = `${s.text.slice(0, start)}${line}\n${" ".repeat(call ? 15 : 8)}`;
    return { text: text + s.text.slice(s.to).replace(/^[ \t]+/, ""), from: text.length, to: text.length };
  }
  let pad = /^\s*/.exec(left)![0];
  const code = strip(left).trimEnd();
  let head = left;
  // A word that closes or divides a block goes back to where the block began.
  if (/^\s+(END_\w+|ELSE|ELSIF\b.*|UNTIL\b.*)\s*;?$/i.test(code)) {
    const opener = openerOf(s.text.slice(0, start));
    if (opener !== null && opener.length < pad.length) {
      pad = opener;
      head = pad + left.trimStart();
    }
  }
  const opens = /\b(THEN|DO|OF|ELSE|REPEAT)$|[(]$/i.test(code) || /^\s*REGION\b/i.test(code) || /^\s*(\d+(\s*(\.\.|,)\s*\d+)*|#?\w+)\s*:$/.test(code);
  const before = `${s.text.slice(0, start)}${head}\n${pad}${opens ? UNIT : ""}`;
  const after = s.text.slice(s.to);
  const word = /^\s*(IF|CASE|FOR|WHILE|REPEAT|REGION)\b/i.exec(code)?.[1]?.toUpperCase();
  const all = strip(s.text);
  const missing = opens && word && count(all, word) > count(all, `END_${word}`) && !after.split("\n")[0]!.trim();
  return { text: `${before}${missing ? `\n${pad}${CLOSED[word]}` : ""}${after}`, from: before.length, to: before.length };
}

/** The indent of the innermost block that is still open. */
function openerOf(text: string): string | null {
  let depth = 0;
  for (const line of text.split("\n").reverse()) {
    const code = strip(line);
    if (/^\s*END_/i.test(code) || /\bEND_REPEAT\b/i.test(code)) depth += 1;
    else if (/^\s*(IF|CASE|FOR|WHILE|REPEAT|REGION)\b/i.test(code) && !/\bEND_/i.test(code)) {
      if (!depth) return /^\s*/.exec(line)![0];
      depth -= 1;
    }
  }
  return null;
}

// -- names -----------------------------------------------------------------------------

/** Another name for a local variable, everywhere but in comments and strings. */
export function renameLocal(text: string, old: string, name: string): string {
  const now = /^[\p{L}_][\p{L}\d_]*$/u.test(name) ? `#${name}` : `#"${name}"`;
  return text.replace(/\/\/[^\n]*|\(\*[\s\S]*?\*\)|'(?:[^'$\n]|\$.)*'|#(?:"([^"\n]*)"|([\p{L}_][\p{L}\d_]*))/gu, (all, quoted?: string, plain?: string) =>
    (quoted ?? plain)?.toLowerCase() === old.toLowerCase() ? now : all);
}
