/** Types in SCL while one types: values that do not fit into their variable, and parameters of calls. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorMember } from "../../../shared/types/mirror";
import { typeOf, type Scope } from "../model/operands";
import { resultOf } from "./functions";

export interface Token {
  text: string;
  kind: string;
  at: number;
}
type Tell = (from: number, length: number, said: string, mild?: boolean) => void;

/** Least and greatest value of the whole numbers. */
const WHOLE: Record<string, [bigint, bigint]> = {
  sint: [-128n, 127n],
  usint: [0n, 255n],
  int: [-32768n, 32767n],
  uint: [0n, 65535n],
  dint: [-2147483648n, 2147483647n],
  udint: [0n, 4294967295n],
  lint: [-(2n ** 63n), 2n ** 63n - 1n],
  ulint: [0n, 2n ** 64n - 1n],
};
const REALS = ["real", "lreal"];
const isNumber = (type: string) => type in WHOLE || REALS.includes(type);
const TIMES = ["time", "ltime", "s5time"];

export type Misfit = "fraction" | "range" | "kind";

/** Why a value of one type does not go into another one by itself, or null when it does or is not known here. */
export function misfit(have: string, want: string): Misfit | null {
  const [a, b] = [have.toLowerCase(), want.toLowerCase()];
  if (a === b) return null;
  if (isNumber(a) && isNumber(b)) {
    if (REALS.includes(a)) return b in WHOLE ? "fraction" : a === "lreal" ? "range" : null;
    if (REALS.includes(b)) return null;
    // Of the same width with and without a sign: depends on the IEC check of the block, so nothing is said.
    const width = ([least, most]: [bigint, bigint]) => most - least;
    return width(WHOLE[a]!) > width(WHOLE[b]!) ? "range" : null;
  }
  // Patterns of bits go into whole numbers and back; these pairs never do.
  const sort = (x: string) => (x === "bool" ? "bool" : isNumber(x) ? "number" : TIMES.includes(x) ? "time" : /^w?(string|char)/.test(x) ? "text" : "");
  const [from, to] = [sort(a), sort(b)];
  return from && to && from !== to ? "kind" : null;
}

const COMPARE = new Set(["=", "<>", "<", ">", "<=", ">="]);
const STEPS = new Set(["+", "-", "*", "/", "(", ")", "MOD"]);

/** The type of an expression, as far as it is plain: operands and calculations. Empty when a function or the like is in it. */
function typeOfTokens(tokens: Token[], scope: Scope): { type: string; literal?: bigint } {
  if (!tokens.length) return { type: "" };
  // `INT_TO_REAL(…)` and nothing else tells its type by its name.
  if (tokens[0]!.kind === "name" && tokens[1]?.text === "(") {
    let open = 0;
    const end = tokens.findIndex((x) => ((open += x.text === "(" ? 1 : x.text === ")" ? -1 : 0), x.text === ")" && open === 0));
    if (end === tokens.length - 1) return { type: resultOf(tokens[0]!.text) };
  }
  let depth = 0;
  for (const token of tokens) {
    if (token.text === "(") depth += 1;
    else if (token.text === ")") depth -= 1;
    // A comparison gives a Bool, whatever it compares.
    else if (depth === 0 && token.kind === "sign" && COMPARE.has(token.text)) return { type: "Bool" };
  }
  const plain = tokens.filter((x) => !["(", ")"].includes(x.text));
  const minus = plain[0]?.text === "-";
  if (plain.length === (minus ? 2 : 1) && /^\d[\d_]*$/.test(plain.at(-1)!.text)) {
    return { type: "Int", literal: BigInt(plain.at(-1)!.text.replaceAll("_", "")) * (minus ? -1n : 1n) };
  }
  let widest = "";
  for (const token of tokens) {
    if (STEPS.has(token.text)) continue;
    if (!["local", "global", "number", "word"].includes(token.kind)) return { type: "" };
    const type = token.kind === "word" && !/^(TRUE|FALSE)$/.test(token.text) ? "" : typeOf(token.text, scope);
    if (!type) return { type: "" };
    // A whole literal takes the type of the others.
    if (/^\d+$/.test(token.text) && widest) continue;
    if (!widest || (misfit(type, widest) !== null && misfit(widest, type) === null)) widest = type;
    else if (misfit(type, widest) === "kind") return { type: "" };
  }
  return { type: widest };
}

function report(value: Token[], want: string, scope: Scope, tell: Tell) {
  const { type, literal } = typeOfTokens(value, scope);
  if (!type || !want) return;
  const [first, last] = [value[0]!, value.at(-1)!];
  const say = (text: string) => tell(first.at, last.at + last.text.length - first.at, text, true);
  const range = WHOLE[want.toLowerCase()];
  if (literal !== undefined) {
    if (range && (literal < range[0] || literal > range[1])) say(t("{0} nie mieści się w {1}", String(literal), want));
    else if (want.toLowerCase() === "bool" && literal !== 0n && literal !== 1n) say(t("{0} to nie jest wartość {1}", String(literal), want));
    return;
  }
  const why = misfit(type, want);
  if (why === "fraction") say(t("{0} do {1}: ułamek przepadnie. TIA Portal wymaga konwersji, na przykład {2}", type, want, `${type.toUpperCase()}_TO_${want.toUpperCase()}`));
  else if (why === "range") say(t("{0} do {1}: wartość może się nie zmieścić. TIA Portal wymaga konwersji, na przykład {2}", type, want, `${type.toUpperCase()}_TO_${want.toUpperCase()}`));
  else if (why) say(t("{0} nie pasuje do {1}", type, want));
}

const bare = (name: string) => name.replace(/^#/, "").replace(/^"|"$/g, "");

/** What can stand between the brackets of a call; nothing when the block is not known. */
function parameters(name: Token, scope: Scope): MirrorMember[] | undefined {
  if (name.kind === "local") {
    const type = typeOf(name.text, scope);
    return type.startsWith('"') ? scope.params?.(bare(type)) : undefined;
  }
  return scope.params?.(bare(name.text));
}

export function checkTypes(tokens: Token[], scope: Scope, tell: Tell) {
  /** From `from` to the end of the value: a comma or a bracket of the same depth, or the end of the statement. */
  const valueFrom = (from: number): Token[] => {
    let depth = 0;
    let i = from;
    for (; i < tokens.length; i++) {
      const { text } = tokens[i]!;
      if (text === "(" || text === "[") depth += 1;
      else if (text === ")" || text === "]") {
        if (depth === 0) break;
        depth -= 1;
      } else if (text === ";" || (text === "," && depth === 0)) break;
    }
    return tokens.slice(from, i);
  };
  const operand = (token: Token | undefined) => token?.kind === "local" || token?.kind === "global";
  for (let i = 0; i < tokens.length; i++) {
    const [token, next] = [tokens[i]!, tokens[i + 1]];
    if (!operand(token) || !next) continue;
    if ([":=", "+=", "-=", "*=", "/="].includes(next.text)) report(valueFrom(i + 2), typeOf(token.text, scope), scope, tell);
    if (next.text !== "(") continue;
    const known = parameters(token, scope);
    if (!known?.length) continue;
    let depth = 0;
    for (let k = i + 1; k < tokens.length; k++) {
      const { text, at } = tokens[k]!;
      if (text === "(") depth += 1;
      else if (text === ")" && --depth === 0) break;
      const sign = tokens[k + 1]?.text;
      if (depth !== 1 || (sign !== ":=" && sign !== "=>") || !["(", ","].includes(tokens[k - 1]?.text ?? "")) continue;
      // Every call has these two.
      if (/^ENO?$/i.test(text)) continue;
      const member = known.find((m) => m.name.toLowerCase() === bare(text).toLowerCase());
      if (!member) {
        tell(at, text.length, t("{0} nie ma parametru {1}", token.text, text), true);
        continue;
      }
      const value = valueFrom(k + 2);
      if (sign === ":=") report(value, member.type, scope, tell);
      else if (value.length === 1 && operand(value[0])) {
        const want = typeOf(value[0]!.text, scope);
        const why = want && misfit(member.type, want);
        if (why) tell(value[0]!.at, value[0]!.text.length, t("Wyjście {0} ma typ {1}, a zmienna {2}", member.name, member.type, want), true);
      }
    }
  }
}
