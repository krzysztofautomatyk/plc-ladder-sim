/** PLC tags of a table while they are written: what is wrong with them. No side effects. */
import { t } from "../../../shared/i18n/index.svelte";
import type { MirrorTag } from "../../../shared/types/mirror";

/** Bits that a type takes; what is not here is not checked. */
const BITS: Record<string, number> = {
  bool: 1, byte: 8, char: 8, sint: 8, usint: 8, word: 16, int: 16, uint: 16, date: 16, s5time: 16, wchar: 16,
  dword: 32, dint: 32, udint: 32, real: 32, time: 32, time_of_day: 32, tod: 32,
};
export const TAG_TYPES = ["Bool", "Byte", "Word", "DWord", "Int", "DInt", "UInt", "UDInt", "SInt", "USInt", "Real", "Time", "Char", "Timer", "Counter"];
const WIDTH: Record<string, number> = { "": 1, X: 1, B: 8, W: 16, D: 32 };

/** `i0.0` and `%I0.0` are the same place. */
export function tidyAddress(text: string): string {
  const plain = text.trim().toUpperCase().replace(/^%?/, "").replace(/\s+/g, "");
  if (!plain) return "";
  // E and A are the German letters.
  return `%${plain.replace(/^E/, "I").replace(/^A/, "Q")}`;
}

function addressWrong(tag: MirrorTag): string {
  const found = /^%(?:([IQM])([XBWD]?)(\d+)(?:\.([0-7]))?|([TC])(\d+))$/.exec(tag.address);
  if (!found) return t("Zły adres: {0}. Przykłady: %I0.0, %QW4, %MD10.", tag.address || "—");
  const [, , size = "", , bit, clock] = found;
  if (clock) return (clock === "T") === (tag.type.toLowerCase() === "timer") && /^(timer|counter)$/i.test(tag.type) ? "" : t("Adres {0} nie pasuje do typu {1}.", tag.address, tag.type);
  const width = WIDTH[size]!;
  if ((width === 1) !== (bit !== undefined)) return t("Zły adres: {0}. Przykłady: %I0.0, %QW4, %MD10.", tag.address);
  const wanted = BITS[tag.type.toLowerCase()];
  return wanted && wanted !== width ? t("Adres {0} nie pasuje do typu {1}.", tag.address, tag.type) : "";
}

/** The mistake in each row, or an empty text. `taken` are the names of the other tables. */
export function tagMistakes(tags: MirrorTag[], taken: ReadonlySet<string>): string[] {
  const count = new Map<string, number>();
  for (const tag of tags) count.set(tag.name.toLowerCase(), (count.get(tag.name.toLowerCase()) ?? 0) + 1);
  return tags.map((tag) => {
    const name = tag.name.toLowerCase();
    if (!tag.name.trim()) return t("Tag nie ma nazwy.");
    if (tag.name.includes('"') || tag.name.length > 128) return t("Tak nie można nazwać tagu.");
    if (count.get(name)! > 1 || taken.has(name)) return t("Tag o nazwie {0} już jest.", tag.name);
    if (!tag.type.trim()) return t("Tag nie ma typu.");
    return tag.constant ? "" : addressWrong(tag);
  });
}

/** The next free place behind the last tag of this type. */
export function nextTag(tags: MirrorTag[]): MirrorTag {
  const last = tags.findLast((x) => !x.constant);
  const at = /^%([IQM])(\d+)\.([0-7])$/.exec(last?.address ?? "");
  const word = /^%([IQM])([BWD])(\d+)$/.exec(last?.address ?? "");
  let address = "%M0.0";
  if (at) address = `%${at[1]}${at[3] === "7" ? Number(at[2]) + 1 : at[2]}.${at[3] === "7" ? 0 : Number(at[3]) + 1}`;
  else if (word) address = `%${word[1]}${word[2]}${Number(word[3]) + WIDTH[word[2]!]! / 8}`;
  const names = new Set(tags.map((x) => x.name.toLowerCase()));
  let n = 1;
  while (names.has(`tag_${n}`)) n++;
  return { name: `Tag_${n}`, type: at || word ? last!.type : "Bool", address, comment: "" };
}
