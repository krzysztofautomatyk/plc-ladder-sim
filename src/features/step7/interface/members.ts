/** Changes of an interface or a data block. A place is `Static.2.0`: the section and the way down. */
import type { MirrorBody, MirrorMember } from "../../../shared/types/mirror";
import { renameIn } from "../model/rename";

export interface Row {
  place: string;
  depth: number;
  member: MirrorMember;
  /** The same name is there twice. */
  twice: boolean;
  /** What stands in the name of the operand behind the block. */
  path: string[];
}
export const isStruct = (type: string) => /^(Array\s*\[.*\]\s*of\s+)?struct$/i.test(type.trim());
/** Places of steps and transitions belong to the sequence. */
export const isOwned = (m: MirrorMember) => /^G7_/.test(m.type);

export function rowsOf(section: string, members: MirrorMember[], shut: ReadonlySet<string>): Row[] {
  const out: Row[] = [];
  const walk = (list: MirrorMember[], at: string, depth: number, above: string[]) => {
    const names = new Map<string, number>();
    for (const m of list) names.set(m.name.toLowerCase(), (names.get(m.name.toLowerCase()) ?? 0) + 1);
    list.forEach((member, i) => {
      const place = `${at}.${i}`;
      const path = [...above, member.name];
      out.push({ place, depth, member, twice: names.get(member.name.toLowerCase())! > 1, path });
      if (isStruct(member.type) && !shut.has(place)) walk(member.members ?? [], place, depth + 1, path);
    });
  };
  walk(members, section, 0, []);
  return out;
}

/** Works on the list that a place is in; `at` is its index there. */
function within(body: MirrorBody, place: string, work: (list: MirrorMember[], at: number) => MirrorMember[]): MirrorBody {
  const parts = place.split(".");
  const name = parts[0]!;
  const way = parts.slice(1).map(Number);
  const down = (list: MirrorMember[], way: number[]): MirrorMember[] =>
    way.length === 1 ? work(list, way[0]!) : list.map((m, i) => (i === way[0] ? { ...m, members: down(m.members ?? [], way.slice(1)) } : m));
  return { ...body, sections: body.sections.map((s) => (s.name === name ? { ...s, members: down(s.members, way) } : s)) };
}

export const editMember = (body: MirrorBody, place: string, more: Partial<MirrorMember>) => within(body, place, (list, at) => list.map((m, i) => (i === at ? { ...m, ...more } : m)));

export function renameMember(body: MirrorBody, place: string, name: string): MirrorBody {
  const top = place.split(".").length === 2;
  const old = top ? body.sections.find((s) => s.name === place.split(".")[0])?.members[Number(place.split(".")[1])]?.name : undefined;
  return editMember(old ? renameIn(body, old, name) : body, place, { name });
}

/** Puts a member in at a place; what was there moves down. */
export const insertMember = (body: MirrorBody, place: string, member: MirrorMember) => within(body, place, (list, at) => list.toSpliced(at, 0, member));
export const dropMember = (body: MirrorBody, place: string) => within(body, place, (list, at) => list.toSpliced(at, 1));

/** One place up or down in its list. */
export function stepMember(body: MirrorBody, place: string, by: 1 | -1): MirrorBody {
  let moved = false;
  const next = within(body, place, (list, at) => {
    if (at + by < 0 || at + by >= list.length) return list;
    moved = true;
    return list.toSpliced(at, 1).toSpliced(at + by, 0, list[at]!);
  });
  return moved ? next : body;
}

/** From one place in front of another one, also in another section. */
export function moveMember(body: MirrorBody, from: string, to: string): MirrorBody {
  if (from === to || to.startsWith(`${from}.`)) return body;
  let taken: MirrorMember | undefined;
  within(body, from, (list, at) => ((taken = list[at]), list));
  if (!taken) return body;
  // A mark keeps the place while the member goes out of its list.
  const mark = {} as MirrorMember;
  const put = within(body, to, (list, at) => list.toSpliced(at, 0, mark));
  const gone = (list: MirrorMember[]): MirrorMember[] => list.flatMap((m) => (m === taken ? [] : m === mark ? [taken!] : m.members ? [{ ...m, members: gone(m.members) }] : [m]));
  return { ...put, sections: put.sections.map((s) => ({ ...s, members: gone(s.members) })) };
}

/** A name that is not there yet: `Speed_1` behind `Speed`. */
export function freeName(list: MirrorMember[], wanted: string): string {
  const taken = new Set(list.map((m) => m.name.toLowerCase()));
  if (!taken.has(wanted.toLowerCase())) return wanted;
  const base = wanted.replace(/_\d+$/, "");
  for (let n = 1; ; n += 1) if (!taken.has(`${base}_${n}`.toLowerCase())) return `${base}_${n}`;
}

const plain = ["Bool", "Byte", "Word", "DWord", "LWord", "SInt", "Int", "DInt", "LInt", "USInt", "UInt", "UDInt", "ULInt", "Real", "LReal", "Char", "WChar", "String", "WString", "Time", "LTime", "S5Time", "Date", "Time_Of_Day", "LTime_Of_Day", "Date_And_Time", "LDT", "DTL"];
const system = ["Struct", "Array[0..9] of Int", "Variant", "IEC_TIMER", "TON_TIME", "TOF_TIME", "TP_TIME", "TONR_TIME", "IEC_COUNTER", "CTU_INT", "CTD_INT", "CTUD_INT", "R_TRIG", "F_TRIG"];
export const TYPES = [...plain, ...system];
export const isType = (text: string, known: (name: string) => boolean): boolean => {
  const of = text.trim().replace(/^Array\s*\[[^\]]+\]\s*of\s+/i, "");
  const name = /^"([^"]+)"$/.exec(of)?.[1];
  if (name) return known(name);
  return /^W?String\s*\[.+\]$/i.test(of) || /^(G7_|CT(U|D|UD)_|T(ON|OF|P|ONR)_|IEC_|HW_|OB_|DB_|Any$|Void$|Pointer$|Timer$|Counter$|Block_|Remote$|PORT$|CONN_|E?VENT_)/i.test(of) || TYPES.some((x) => x.toLowerCase() === of.toLowerCase()) || /^(TOD|LTOD|DT)$/i.test(of);
};
