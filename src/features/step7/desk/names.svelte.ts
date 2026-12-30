/** The names that the open block can use, and new instances for what it calls. */
import type { MirrorMember, MirrorPart } from "../../../shared/types/mirror";
import { SYSTEM } from "../../mirror/data/dbTree";
import { mirror } from "../../mirror/mirror.svelte";
import { membersOf } from "../../mirror/names";
import { known } from "../model/instructions";
import { localsOf, type Scope } from "../model/operands";
import type { Session } from "../session/session.svelte";
import { sessions } from "../session/sessions.svelte";

/** Members of a data block or type; an instance has those of its block. */
function inside(name: string): MirrorMember[] | undefined {
  const own = membersOf(name);
  if (own?.length) return own;
  const item = mirror.byName.get(name.toLowerCase());
  const of = item && mirror.item(item.id)?.body?.facts.InstanceOfName;
  if (!of) return own ?? undefined;
  return SYSTEM[of.toUpperCase()] ?? (/^CT(U|D|UD)_/i.test(of) ? SYSTEM.IEC_COUNTER : (membersOf(of) ?? undefined));
}

/** What a call of a block, or of its instance, can have between the brackets. Blocks of Siemens are not in the project. */
function params(name: string): MirrorMember[] | undefined {
  const item = mirror.byName.get(name.toLowerCase());
  const of = item?.class?.endsWith("DB") ? mirror.item(item.id)?.body?.facts.InstanceOfName : name;
  // Loads the block when it is not there yet.
  if (!of || !membersOf(of)) return undefined;
  const block = mirror.byName.get(of.toLowerCase());
  if (!block || !["FB", "FC"].includes(block.class ?? "")) return undefined;
  const sections = mirror.item(block.id)?.body?.sections.filter((s) => ["Input", "Output", "InOut"].includes(s.name));
  return sections?.flatMap((s) => s.members);
}

export class Names {
  private readonly session: () => Session;
  private readonly tags = $derived.by(() => mirror.allTags.map((tag) => ({ ...tag, comment: mirror.tr(tag.comment) })));
  private readonly data = $derived.by(() => [...mirror.byName.values()].filter((i) => i.class?.endsWith("DB")).map((i) => i.name));
  private readonly blocks = $derived.by(() => [...mirror.byName.values()].filter((i) => !i.class?.endsWith("DB")).map((i) => i.name));
  private readonly local = $derived.by(() => localsOf(this.session().body));

  constructor(session: () => Session) {
    this.session = session;
  }

  scope = (): Scope => ({ local: this.local, tags: this.tags, data: this.data, blocks: this.blocks, inside, params });

  /** A place for the values of a timer, a counter or an FB: in the FB itself, or a new data block. */
  instance = async (part: MirrorPart, kind: string): Promise<string> => {
    const type = part.call ? part.name : (known(part)?.instance ?? "");
    if (!type) return "";
    const base = part.call ? part.name : /^CT/.test(type) ? "IEC_Counter_0" : /^T/.test(type) ? "IEC_Timer_0" : type;
    const session = this.session();
    const free = (name: string, taken: (name: string) => boolean) => {
      for (let n = 0; ; n += 1) if (!taken(n ? `${name}_${n}` : name)) return n ? `${name}_${n}` : name;
    };
    const { body } = session;
    // Only an FB keeps values from one cycle to the next, whatever else its interface lists.
    if (sessions.itemOf(session)?.class === "FB" && body.sections.some((s) => s.name === "Static")) {
      const all = localsOf(body).map((m) => m.name.toLowerCase());
      const name = free(`${base}_Instance`, (n) => all.includes(n.toLowerCase()));
      const place: MirrorMember = { name, type: part.call ? `"${part.name}"` : type };
      session.set({ ...body, sections: body.sections.map((s) => (s.name === "Static" ? { ...s, members: [...s.members, place] } : s)) }, kind);
      return `#${/^[\p{L}_][\p{L}\d_]*$/u.test(name) ? name : `"${name}"`}`;
    }
    const name = free(`${base}_DB`, (n) => mirror.byName.has(n.toLowerCase()));
    return (await sessions.create("DB", name, "DB", type, true)) ? `"${name}"` : "";
  };
}
