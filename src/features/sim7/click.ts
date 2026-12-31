/** What a click on a variable of a running block means: which variable is meant, and whether a value written once would stay. */
import type { MirrorPart, MirrorUse } from "../../shared/types/mirror";
import { outOfCall } from "../mirror/blocks/operands";
import { isName } from "../step7/ladfbd/power";
import { within } from "./live";

/** The box that calls the watched block, with the instance of the block that it stands in. */
export interface Caller {
  part: MirrorPart;
  instance: string;
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** The box behind a call; nothing when several could be meant. */
export function callerOf(parts: MirrorPart[], name: string, instance: string): Caller | null {
  const all = parts.flatMap((part): Caller[] => {
    if (!part.call || !same(part.name, name)) return [];
    const own = part.instance ?? "";
    if (!own || !instance) return own === instance ? [{ part, instance: "" }] : [];
    if (!own.startsWith("#")) return same(own, instance) ? [{ part, instance: "" }] : [];
    // An instance within an instance has the name of both.
    const end = `.${own.slice(1)}`;
    return instance.toLowerCase().endsWith(end.toLowerCase()) ? [{ part, instance: instance.slice(0, -end.length) }] : [];
  });
  return all.length === 1 ? all[0]! : null;
}

export interface Meant {
  /** The variable by its whole name; empty when the window cannot reach it. */
  name: string;
  /** The parameter that it stands behind. */
  via: string;
  /** Every call writes over it. */
  fed: boolean;
}

/** A parameter only passes a value on: meant is the variable that the caller has wired to it. */
export function meant(name: string, instance: string, caller: Caller | null): Meant {
  const own: Meant = { name: within(name, instance), via: "", fed: false };
  if (!name.startsWith("#") || !caller) return own;
  const reads = outOfCall({ ...caller.part, writes: {} }, name);
  if (reads && isName(reads)) {
    const behind = within(reads, caller.instance);
    return behind ? { name: behind, via: name, fed: false } : { ...own, fed: true };
  }
  const input = caller.part.pins?.some(([pin, section]) => section === "Input" && same(name.replace(/^#"?|"$/g, "").split(".")[0]!, pin));
  return { ...own, fed: !!input };
}

/** A set and a reset leave the bit alone in between, so a value written once can stay. */
export const writes = (uses: MirrorUse[]) => uses.some((u) => u.access.includes("W") && !["SCoil", "RCoil"].includes(u.at));

export type Deed = "release" | "force" | "write";
export const deed = (now: { forced: boolean }, steady: boolean): Deed => (now.forced ? "release" : steady ? "force" : "write");
