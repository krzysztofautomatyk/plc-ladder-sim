/**
 * The members of a data block, an interface or a data type as a tree. TIA Portal writes only
 * the name of a data type into its files, so what is inside comes from the type itself, or
 * from the interface of the FB of a multi-instance.
 */
import type { MirrorMember } from "../../../shared/types/mirror";

export interface TreeNode {
  /** The operand, for example `"DB".Motor[1].Speed`; without a block only the way. */
  key: string;
  name: string;
  type: string;
  start: string;
  depth: number;
  parent: string;
  member: MirrorMember;
  /** Whether something can be inside. */
  inner: boolean;
  /** Indexes of the arrays above, as TIA Portal names an element. */
  at: string[];
}

/** Members of a type: `undefined` while it is loaded, null when there is none like this. */
export type Resolve = (type: string) => MirrorMember[] | null | undefined;

const MOST = 400;
const m = (name: string, type: string): MirrorMember => ({ name, type });

/** What the types of the system have inside. */
export const SYSTEM: Record<string, MirrorMember[]> = {
  IEC_TIMER: [m("PT", "Time"), m("ET", "Time"), m("IN", "Bool"), m("Q", "Bool")],
  IEC_COUNTER: [m("CU", "Bool"), m("CD", "Bool"), m("R", "Bool"), m("LD", "Bool"), m("QU", "Bool"), m("QD", "Bool"), m("PV", "Int"), m("CV", "Int")],
  DTL: [
    m("YEAR", "UInt"),
    m("MONTH", "USInt"),
    m("DAY", "USInt"),
    m("WEEKDAY", "USInt"),
    m("HOUR", "USInt"),
    m("MINUTE", "USInt"),
    m("SECOND", "USInt"),
    m("NANOSECOND", "UDInt"),
  ],
};
for (const name of ["TON_TIME", "TOF_TIME", "TP_TIME", "TONR_TIME"]) SYSTEM[name] = SYSTEM.IEC_TIMER!;

export const quoted = (name: string) => (/^[\p{L}_][\p{L}\d_]*$/u.test(name) ? name : `"${name}"`);

/** `Array[1..2, 0..3] of "T"` as its limits and what it is of. */
export function arrayOf(type: string): { limits: [number, number][]; of: string } | null {
  const found = type.match(/^Array\s*\[([^\]]+)\]\s*of\s+(.+)$/i);
  if (!found) return null;
  const limits = found[1]!.split(",").map((part): [number, number] => {
    const [low, high] = part.split("..").map((n) => Number(n.trim()));
    return [low!, high!];
  });
  // A limit can be the name of a constant, which is not known here.
  return limits.every(([a, b]) => Number.isInteger(a) && Number.isInteger(b)) ? { limits, of: found[2]! } : null;
}

function* indexes(limits: [number, number][]): Generator<number[]> {
  const [first, ...rest] = limits;
  if (!first) return void (yield []);
  for (let i = first[0]; i <= first[1]; i++) for (const more of indexes(rest)) yield [i, ...more];
}

const typeName = (type: string) => type.match(/^"([^"]+)"$/)?.[1] ?? "";
const isStruct = (type: string) => /^struct$/i.test(type);

const hasInner = (type: string, member: MirrorMember) => !!arrayOf(type) || isStruct(type) || !!typeName(type) || type in SYSTEM || !!member.members?.length;

function node(member: MirrorMember, key: string, name: string, type: string, parent: TreeNode | null, at: string[]): TreeNode {
  const element = at.length ? member.elements?.find(([path]) => path.replace(/\s/g, "") === at.join(","))?.[1] : undefined;
  return {
    key,
    name,
    type,
    start: element ?? member.start ?? "",
    depth: parent ? parent.depth + 1 : 0,
    parent: parent?.key ?? "",
    member,
    inner: hasInner(type, member),
    at,
  };
}

export const roots = (members: MirrorMember[], path: string): TreeNode[] =>
  members.map((member) => node(member, `${path}${quoted(member.name)}`, member.name, member.type, null, []));

/** What is inside a node; `undefined` while the type is still loaded. */
export function childrenOf(parent: TreeNode, resolve: Resolve): TreeNode[] | undefined {
  const { member, type, at } = parent;
  const array = arrayOf(type);
  if (array) {
    const out: TreeNode[] = [];
    for (const index of indexes(array.limits)) {
      if (out.length === MOST) break;
      const text = index.join(",");
      out.push(node(member, `${parent.key}[${text}]`, `[${text}]`, array.of, parent, [...at, text]));
    }
    return out;
  }
  let inside: MirrorMember[] | null | undefined = SYSTEM[type];
  if (!inside && typeName(type)) {
    inside = resolve(typeName(type));
    if (inside === undefined) return undefined;
  }
  const own = member.members ?? [];
  if (inside && own.length) {
    // The block has only what differs from its type.
    const changed = new Map(own.map((o) => [o.name, o]));
    inside = inside.map((i) => ({ ...i, ...changed.get(i.name) }));
  }
  return (inside ?? own).map((child) => node(child, `${parent.key}.${quoted(child.name)}`, child.name, child.type, parent, at));
}

/** The rows on the screen: what is open, and everything in it. */
export function rows(top: TreeNode[], open: ReadonlySet<string>, resolve: Resolve): { node: TreeNode; loading: boolean }[] {
  const out: { node: TreeNode; loading: boolean }[] = [];
  const walk = (list: TreeNode[]) => {
    for (const n of list) {
      const inside = n.inner && open.has(n.key) ? childrenOf(n, resolve) : [];
      out.push({ node: n, loading: inside === undefined });
      if (inside) walk(inside);
    }
  };
  walk(top);
  return out;
}

/** The nodes above an operand, from the block down, and the node itself if it is there. */
export function wayTo(operand: string, top: TreeNode[], resolve: Resolve): TreeNode[] {
  const way: TreeNode[] = [];
  let list: TreeNode[] | undefined = top;
  while (list) {
    const next: TreeNode | undefined = list.find(
      (n) => operand === n.key || (operand.startsWith(n.key) && ".[".includes(operand[n.key.length]!)),
    );
    if (!next) break;
    way.push(next);
    if (next.key === operand) break;
    list = childrenOf(next, resolve);
  }
  return way;
}
