/** Following one variable through the calls of a program. */
import type { MirrorPart } from "../../../shared/types/mirror";

const within = (a: string, b: string) => a === b || (a.startsWith(b) && ".[".includes(a[b.length]!));

/** The same variable, a part of it, or the whole that it is in. */
export const touches = (operand: string, wanted: string) =>
  !!operand && !!wanted && (within(operand, wanted) || within(wanted, operand));

function wired(part: MirrorPart): [pin: string, operand: string][] {
  const writes = Object.entries(part.writes ?? {}).flatMap(([pin, list]) => list.map((o): [string, string] => [pin, o]));
  return [...Object.entries(part.reads ?? {}), ...writes];
}

const plain = (name: string) => (/^[\p{L}_][\p{L}\d_]*$/u.test(name) ? name : `"${name}"`);

/** What a variable is called inside the block that is called: the parameter it is wired to. */
export function intoCall(part: MirrorPart | undefined, wanted: string): string {
  // A global one is the same everywhere.
  const same = wanted.startsWith("#") ? "" : wanted;
  if (!part || !wanted) return same;
  const found = wired(part).find(([, operand]) => touches(operand, wanted));
  if (!found) return same;
  const [pin, operand] = found;
  return `#${plain(pin)}${wanted.startsWith(operand) ? wanted.slice(operand.length) : ""}`;
}

/** The way back: what is wired to the parameter in the block that calls. */
export function outOfCall(part: MirrorPart | undefined, wanted: string): string {
  if (!wanted.startsWith("#")) return wanted;
  if (!part) return "";
  for (const [pin, operand] of wired(part)) {
    const own = `#${plain(pin)}`;
    if (within(wanted, own)) return operand + wanted.slice(own.length);
  }
  return "";
}
