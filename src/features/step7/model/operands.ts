/** The names that a block can use: what fits while one is typing, and how a name is written in full. */
import type { MirrorBody, MirrorMember, MirrorTag } from "../../../shared/types/mirror";
import { quoted, SYSTEM } from "../../mirror/data/dbTree";

export interface Scope {
  /** The interface of the open block. */
  local: MirrorMember[];
  tags: MirrorTag[];
  /** Data blocks by name. */
  data: string[];
  /** FBs, FCs and data types: they can be called and named, but hold no value. */
  blocks?: string[];
  /** Members of a data block or data type, when they are known already. */
  inside: (name: string) => MirrorMember[] | undefined;
  /** Parameters of a block, or of the block of an instance, when they are known already. */
  params?: (name: string) => MirrorMember[] | undefined;
}
export interface Offer {
  text: string;
  type: string;
  note: string;
}

export const localsOf = (body: MirrorBody): MirrorMember[] => body.sections.filter((s) => s.name !== "Return").flatMap((s) => s.members);

const bare = (name: string) => name.replace(/^#/, "").replace(/^"|"$/g, "");
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** The parts of a path: `"DB".motor[3].on` gives `"DB"`, `motor[3]`, `on`. */
export const steps = (path: string): string[] => path.match(/(?:"[^"]*"?|[^."])+/g) ?? [];

function membersOfType(type: string, scope: Scope, own?: MirrorMember[]): MirrorMember[] {
  if (own?.length) return own;
  const element = type.match(/^Array\s*\[.*?\]\s*of\s+(.+)$/i)?.[1] ?? type;
  return scope.inside(bare(element)) ?? SYSTEM[bare(element).toUpperCase()] ?? counter(element) ?? [];
}

/** Counters have their type in the name; what is inside is the same. */
const counter = (type: string) => (/^CT(U|D|UD)_/i.test(type) ? SYSTEM.IEC_COUNTER : undefined);

/** The members that can follow after a path, or null when it leads nowhere. */
function after(path: string[], scope: Scope): MirrorMember[] | null {
  const [first = "", ...rest] = path;
  let here: MirrorMember[];
  const local = !first.startsWith('"') && scope.local.find((m) => same(m.name, bare(first.replace(/\[.*$/, ""))));
  if (local) here = membersOfType(local.type, scope, local.members);
  else {
    const db = scope.data.find((d) => same(d, bare(first)));
    if (!db) return null;
    here = scope.inside(db) ?? [];
  }
  for (const step of rest) {
    const next = here.find((m) => same(m.name, bare(step.replace(/\[.*$/, ""))));
    if (!next) return null;
    here = membersOfType(next.type, scope, next.members);
  }
  return here;
}

/** The data block whose members are asked for, so that it can be loaded. */
export const blockOf = (text: string, scope: Scope): string => {
  const parts = steps(text);
  return (text.includes(".") && scope.data.find((d) => same(d, bare(parts[0] ?? "")))) || "";
};

const NUMBERS = /^(S|US|U|D|UD)?Int$|^L?Real$|^(D|L)?Word$|^Byte$/;
/** Whether a variable of `have` can stand where `want` is asked for. */
export const goes = (have: string, want: string) => !want || same(have, want) || (NUMBERS.test(have) && NUMBERS.test(want)) || /^(Struct|Array)/i.test(have);

/** What fits to a text that is being typed, the best first. */
export function offers(text: string, type: string, scope: Scope, most = 40): Offer[] {
  const at = Math.max(text.lastIndexOf("."), -1);
  const inside = at >= 0 && !/^[\d-]/.test(text);
  const wanted = bare(inside ? text.slice(at + 1) : text).toLowerCase();
  const all: Offer[] = [];
  if (inside) {
    const path = steps(text.slice(0, at));
    const base = qualify(text.slice(0, at), scope);
    for (const m of after(path, scope) ?? []) all.push({ text: `${base}.${quoted(m.name)}`, type: m.type, note: m.comment ?? "" });
  } else {
    if (!/^["%]/.test(text)) for (const m of scope.local) all.push({ text: `#${quoted(m.name)}`, type: m.type, note: m.comment ?? "" });
    if (!text.startsWith("#")) {
      for (const tag of scope.tags) all.push({ text: `"${tag.name}"`, type: tag.type, note: `${tag.address} ${tag.comment}`.trim() });
      for (const name of scope.data) all.push({ text: `"${name}".`, type: "", note: "DB" });
    }
  }
  const rank = (o: Offer) => {
    const name = bare(inside ? o.text.slice(o.text.lastIndexOf(".") + 1) : o.text.replace(/\.$/, "")).toLowerCase();
    const found = name.startsWith(wanted) ? 0 : name.includes(wanted) ? 2 : o.note.toLowerCase().includes(wanted.replace(/^%/, "")) ? 4 : -1;
    if (found < 0) return -1;
    return found + (o.type && !goes(o.type, type) ? 5 : 0);
  };
  return all
    .map((o) => ({ o, at: rank(o) }))
    .filter(({ at }) => at >= 0)
    .sort((a, b) => a.at - b.at)
    .slice(0, most)
    .map(({ o }) => o);
}

const ADDRESS = /^(?:[IQMEA](?:\d+\.[0-7]|[BWD]\d+)|DB\d+\.DB[XBWD]\d+(?:\.[0-7])?)(?::P)?$/i;
const VALUE = /^(?:[-+]?\d|'|TRUE$|FALSE$|NULL$|(?:T|LT|S5T|D|TOD|DT|LTOD|C|P|B|W|DW|L|TIME|DATE|BYTE|WORD|DWORD|INT|DINT|UINT|REAL|BOOL|2|8|16)#)/i;

/** A name in full: `start` becomes `#start` or `"start"`, `i0.0` becomes `%I0.0`. */
export function qualify(text: string, scope: Scope): string {
  const value = text.trim();
  if (!value || /^[#"%]/.test(value)) return value;
  if (VALUE.test(value)) return /^(true|false)$/i.test(value) ? value.toUpperCase() : value;
  if (ADDRESS.test(value)) return `%${value.toUpperCase().replace(/^E/, "I").replace(/^A/, "Q")}`;
  const cut = value.search(/[.[]/);
  const [name, rest] = cut < 0 ? [value, ""] : [value.slice(0, cut), value.slice(cut)];
  const local = scope.local.find((m) => same(m.name, name));
  if (local) return `#${quoted(local.name)}${rest}`;
  const tag = scope.tags.find((t) => same(t.name, value));
  if (tag) return `"${tag.name}"`;
  const db = scope.data.find((d) => same(d, name));
  return db ? `"${db}"${rest}` : `"${name}"${rest}`;
}

/** The type of an operand, or nothing when it is not known here. */
export function typeOf(text: string, scope: Scope): string {
  if (/^-?\d+$/.test(text)) return "Int";
  if (/^-?\d+\.\d/.test(text)) return "Real";
  const path = steps(text);
  if (path.length > 1) return after(path.slice(0, -1), scope)?.find((m) => same(m.name, bare(path.at(-1)!.replace(/\[.*$/, ""))))?.type ?? "";
  if (text.startsWith("#")) {
    const type = scope.local.find((m) => same(m.name, bare(text.replace(/\[.*$/, ""))))?.type ?? "";
    return text.includes("[") ? (type.match(/of\s+(.+)$/i)?.[1] ?? "") : type;
  }
  if (text.startsWith('"')) return scope.tags.find((t) => same(t.name, bare(text)))?.type ?? "";
  return /^(TRUE|FALSE)$/i.test(text) ? "Bool" : /^(T|TIME)#/i.test(text) ? "Time" : "";
}

/** A name that nothing in the block and the project has. */
export function unknown(text: string, scope: Scope): boolean {
  if (/^#/.test(text)) return !scope.local.some((m) => same(m.name, bare(steps(text)[0]!.replace(/\[.*$/, ""))));
  if (!text.startsWith('"')) return false;
  const first = bare(steps(text)[0]!);
  return !scope.tags.some((t) => same(t.name, first)) && ![...scope.data, ...(scope.blocks ?? [])].some((d) => same(d, first));
}
