/** Names of the variables of the imported project, as far as they are known, while one types. */
import { childrenOf, roots, type TreeNode } from "./data/dbTree";
import { mirror } from "./mirror.svelte";
import type { MirrorMember } from "../../shared/types/mirror";

/** Members of a type or a block of the project, which is loaded when it is needed. */
export function membersOf(name: string): MirrorMember[] | null | undefined {
  const item = mirror.byName.get(name.toLowerCase());
  if (!item || item.error || item.kind === "system") return null;
  const body = mirror.item(item.id)?.body;
  if (!body) {
    queueMicrotask(() => void mirror.load(item.id));
    return undefined;
  }
  return body.sections.filter((s) => s.name !== "Temp" && s.name !== "Constant" && s.name !== "Return").flatMap((s) => s.members);
}

/** The operand that ends where the cursor is. */
export const operandBefore = (text: string): string => text.match(/(?:"[^"]*(?:"|$)|[\p{L}\p{N}_%.:#[\],])+$/u)?.[0] ?? "";

export interface Hint {
  name: string;
  type: string;
  /** Something is inside, so that one goes on typing. */
  inner: boolean;
}

/** What can stand in place of an unfinished operand. */
export function hintsFor(operand: string, most = 60): Hint[] {
  const wanted = operand.toLowerCase();
  const db = operand.match(/^"([^"]+)"\./);
  if (db) {
    const members = membersOf(db[1]!);
    if (!members) return [];
    let nodes: TreeNode[] = roots(members, db[0]);
    // Down along what is written already, one member after the other.
    for (let next = true; next; ) {
      const inside = nodes.find((n) => n.inner && (wanted.startsWith(`${n.key.toLowerCase()}.`) || wanted.startsWith(`${n.key.toLowerCase()}[`)));
      const below = inside && childrenOf(inside, membersOf);
      next = !!below;
      if (below) nodes = below;
    }
    const starts = nodes.filter((n) => n.key.toLowerCase().startsWith(wanted));
    const last = wanted.slice(wanted.lastIndexOf(".") + 1).replace(/"/g, "");
    const found = starts.length ? starts : nodes.filter((n) => n.name.toLowerCase().includes(last));
    return found.slice(0, most).map((n) => ({ name: n.key, type: n.type, inner: n.inner }));
  }
  const bare = wanted.replace(/"/g, "");
  if (!bare) return [];
  const hit = (name: string) => name.toLowerCase().includes(bare);
  const tags = mirror.tagNames.filter(hit).map((n): Hint => ({ name: `"${n}"`, type: "Tag", inner: false }));
  const data = [...mirror.byName.values()].filter((i) => i.class?.endsWith("DB") && hit(i.name)).map((i): Hint => ({ name: `"${i.name}"`, type: "DB", inner: true }));
  return [...data.slice(0, most / 2), ...tags].slice(0, most);
}
