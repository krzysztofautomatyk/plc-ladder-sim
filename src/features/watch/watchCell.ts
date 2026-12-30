/** What a cell of a watch table shows and what a click on it writes. */
import { t } from "../../shared/i18n/index.svelte";
import { dialogs } from "../../shared/stores/dialogs.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { formatAddress, parseVarString, type ParsedVar } from "../../shared/ladder/address/addressFormat";
import { readMemoryValue } from "../../shared/ladder/memoryRead";
import type { WatchAccess, WatchColor, WatchColorCondition, WatchItem, WatchWriteMode } from "../../shared/types";

function symFor(parsed: ParsedVar) {
  return plc.symbols.find(
    (s) => s.area === parsed.address.area && s.index === parsed.address.index,
  );
}

export function nameFor(parsed: ParsedVar): string {
  return (symFor(parsed)?.name ?? parsed.display).trim() || parsed.display;
}

export function descFor(parsed: ParsedVar): string {
  return (symFor(parsed)?.comment ?? "").trim();
}

export function itemParsed(item: WatchItem): ParsedVar | null {
  if (item.tagId) {
    const sym = plc.symbols.find((s) => s.id === item.tagId);
    if (sym) {
      const bit = parseVarString(item.address)?.bit ?? null;
      const resolved = parseVarString(
        formatAddress({ area: sym.area, index: sym.index, bit }),
      );
      if (resolved) return resolved;
    }
  }
  return parseVarString(item.address);
}

export function isWord(parsed: ParsedVar): boolean {
  if (parsed.bit != null || parsed.prefix === "T" || parsed.prefix === "C") return false;
  const area = parsed.address.area;
  return area === "holding" || area === "memory_word" || area === "input_reg";
}

export function valueOf(parsed: ParsedVar): boolean | number {
  // The bit of a timer or counter is kept in a register of its bank.
  const value = readMemoryValue(plc.memory, parsed.address);
  return isWord(parsed) ? value : value !== 0;
}

export function canToggleInput(parsed: ParsedVar): boolean {
  const area = parsed.address.area;
  return parsed.bit == null && (area === "discrete" || area === "memory_bit");
}

export function canToggleCoil(parsed: ParsedVar): boolean {
  return (
    parsed.bit == null &&
    parsed.address.area === "coil" &&
    plc.status?.run_state !== "run"
  );
}

export function canForce(parsed: ParsedVar): boolean {
  if (parsed.bit != null) return false;
  const a = parsed.address;
  if (a.area === "memory_word") return true;
  // Holding registers R2048+ / R3072+ are timer/counter banks: read only here.
  return a.area === "holding" && a.index < 2048;
}

export function accessOf(item: WatchItem): WatchAccess {
  return item.access === "ro" ? "ro" : "rw";
}


function isColorActive(item: WatchItem, value: boolean | number): boolean {
  const when: WatchColorCondition = item.colorWhen ?? "on";
  if (when === "always") return true;
  if (when === "off") return !Boolean(value);
  return Boolean(value);
}

export function writeHint(mode: WatchWriteMode): string {
  if (mode === "hold1") return t("przytrzymaj = 1, puść = 0");
  if (mode === "hold0") return t("przytrzymaj = 0, puść = 1");
  return t("klik = przełącz 0/1");
}

/** The colour of a cell while its condition holds. */
export function colorNow(
  item: WatchItem,
  parsed: ParsedVar | null,
  colors: WatchColor[],
): WatchColor | null {
  const color = parsed && item.colorId ? colors.find((c) => c.id === item.colorId) : null;
  return color && parsed && isColorActive(item, valueOf(parsed)) ? color : null;
}

export function writeModeOf(item: WatchItem): WatchWriteMode {
  return item.writeMode === "hold1" || item.writeMode === "hold0" ? item.writeMode : "toggle";
}

async function writeBit(parsed: ParsedVar, value: boolean) {
  const area = parsed.address.area;
  if (area === "discrete") await plc.setDiscreteValue(parsed.address.index, value);
  else if (area === "memory_bit") await plc.setMemoryBitValue(parsed.address.index, value);
  else if (area === "coil") await plc.setCoilValue(parsed.address.index, value);
}

export async function holdBit(parsed: ParsedVar, mode: WatchWriteMode, pressed: boolean) {
  if (mode === "toggle") return;
  await writeBit(parsed, mode === "hold1" ? pressed : !pressed);
}

export async function toggleItem(parsed: ParsedVar) {
  const area = parsed.address.area;
  if (area === "discrete") await plc.toggleDiscrete(parsed.address.index);
  else if (area === "memory_bit") await plc.toggleMemoryBit(parsed.address.index);
  else if (area === "coil") await plc.toggleCoil(parsed.address.index);
}

/** What may be written into a register from this table. */
export const rangeOf = (item: WatchItem) => ({ min: item.min ?? 0, max: item.max ?? 65535 });

export async function writeWord(parsed: ParsedVar, value: number) {
  const { area, index } = parsed.address;
  if (area === "memory_word") await plc.setMemoryWord(index, value);
  else if (area === "holding") await plc.setHolding(index, value);
}

export async function openForce(parsed: ParsedVar, item: WatchItem) {
  const { area } = parsed.address;
  if (area !== "holding" && area !== "memory_word") return;
  const now = valueOf(parsed);
  const typed = await dialogs.prompt({
    title: t("Zmień wartość {0}", parsed.display),
    subtitle: [nameFor(parsed), descFor(parsed)].filter((t) => t && t !== parsed.display).join(" · "),
    label: t("Nowa wartość"),
    value: String(typeof now === "number" ? now : 0),
    confirmLabel: t("Zastosuj"),
    number: rangeOf(item),
    slider: true,
  });
  if (typed === null) return;
  const value = Number(typed);
  await writeWord(parsed, value);
  plc.message = t("Wymuszono {0} = {1}", parsed.display, value);
}
