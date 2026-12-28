/**
 * Canonical PLC variable notation:
 *   I / Q / M / MR / R / IW  — process image
 *   TV0 / CV0               — timer/counter current value (word) → holding bank
 *   T0 / C0                 — timer/counter done bit (word Q in bank)
 *
 * TV/CV compile as holding addresses so MOVE/math can copy T/C → R.
 * Pure bit areas (I/Q/M) reject .bit syntax.
 */
import type { Address, Controller, MemArea, PlcSymbol } from "../../../shared/lib/types";
import { SvelteMap } from "svelte/reactivity";
import { formatSiemens, parseSiemens } from "./siemensAddress";

/**
 * Notation of the open project. One value for the window, as only one project is
 * open; the store sets it before it puts the project in.
 */
let notation: Controller = "plc_sim";

export function setNotation(controller: Controller) {
  notation = controller;
}

export const isSiemens = () => notation === "siemens";

/**
 * Names of the members of data blocks, such as `Motor.Speed`, by their place in the
 * memory. A block with optimized access gives them no address to show.
 */
const members = new SvelteMap<string, string>();

export function setMembers(symbols: PlcSymbol[]) {
  const now = new Map(symbols.filter((s) => s.name.includes(".")).map((s) => [`${s.area}:${s.index}`, s.name]));
  for (const key of [...members.keys()]) if (!now.has(key)) members.delete(key);
  for (const [key, name] of now) if (members.get(key) !== name) members.set(key, name);
}

function siemensText(a: Address): string {
  const member = members.size ? members.get(`${a.area}:${a.index}`) : undefined;
  return member ? member + (a.bit != null ? `.X${a.bit}` : "") : formatSiemens(a);
}

function siemensAddress(text: string): Address | null {
  const plain = parseSiemens(text);
  if (plain || !members.size) return plain;
  const m = text.trim().replace(/"/g, "").match(/^(.*?)(?:\.%?X(\d|1[0-5]))?$/i);
  for (const [key, name] of members) {
    if (name.toLowerCase() !== m?.[1]?.toLowerCase()) continue;
    const [area, index] = key.split(":");
    return { area: area as MemArea, index: Number(index), ...(m[2] ? { bit: Number(m[2]) } : {}) };
  }
  return null;
}

/** Must match backend `TIMER_HR_BASE` / `COUNTER_HR_BASE`. */
export const TIMER_HR_BASE = 2048;
export const COUNTER_HR_BASE = 3072;

export type VarPrefix = "I" | "Q" | "M" | "R" | "MR" | "IW" | "TV" | "CV" | "T" | "C" | "#";

export interface ParsedVar {
  prefix: VarPrefix;
  index: number;
  bit: number | null;
  address: Address;
  display: string;
}

/** Name of the memory of a timer or counter: T0, or its instance DB. */
export function instanceName(letter: "T" | "C", n: number): string {
  if (!isSiemens()) return `${letter}${n}`;
  return `IEC_${letter === "T" ? "Timer" : "Counter"}_${n}_DB`;
}

export function timerValueAddress(n: number): Address {
  return { area: "holding", index: TIMER_HR_BASE + 2 * n };
}

export function timerDoneAddress(n: number): Address {
  return { area: "holding", index: TIMER_HR_BASE + 2 * n + 1 };
}

export function counterValueAddress(n: number): Address {
  return { area: "holding", index: COUNTER_HR_BASE + 2 * n };
}

export function counterDoneAddress(n: number): Address {
  return { area: "holding", index: COUNTER_HR_BASE + 2 * n + 1 };
}

/** Map UI prefix → memory area (TV/CV/T/C map via dedicated helpers in parse). */
export function prefixToArea(prefix: VarPrefix): MemArea {
  switch (prefix) {
    case "I":
      return "discrete";
    case "Q":
      return "coil";
    case "M":
      return "memory_bit";
    case "MR":
      return "memory_word";
    case "R":
    case "TV":
    case "CV":
    case "T":
    case "C":
      return "holding";
    case "IW":
      return "input_reg";
    case "#":
      return "constant";
  }
}

export function areaToPrefix(area: MemArea, _hasBit: boolean): VarPrefix {
  switch (area) {
    case "discrete":
      return "I";
    case "coil":
      return "Q";
    case "memory_bit":
      return "M";
    case "memory_word":
      return "MR";
    case "holding":
      return "R";
    case "input_reg":
      return "IW";
    case "constant":
      return "#";
  }
}

/** Pretty-print holding bank addresses as TV/CV/T/C when they land in T/C banks. */
function formatHolding(index: number, bit: number | null | undefined): string {
  if (bit != null) {
    return `R${index}.${bit}`;
  }
  // Timer value bank: even offsets from TIMER_HR_BASE
  if (index >= TIMER_HR_BASE && index < TIMER_HR_BASE + 512) {
    const off = index - TIMER_HR_BASE;
    if (off % 2 === 0) return `TV${off / 2}`;
    return `T${(off - 1) / 2}`;
  }
  if (index >= COUNTER_HR_BASE && index < COUNTER_HR_BASE + 512) {
    const off = index - COUNTER_HR_BASE;
    if (off % 2 === 0) return `CV${off / 2}`;
    return `C${(off - 1) / 2}`;
  }
  return `R${index}`;
}

export function formatAddress(addr: Address | null | undefined): string {
  if (!addr) return "—";
  if (notation === "siemens") return siemensText(addr);
  const bit = addr.bit;
  switch (addr.area) {
    case "discrete":
      return `I${addr.index}`;
    case "coil":
      return `Q${addr.index}`;
    case "memory_bit":
      return `M${addr.index}`;
    case "memory_word":
      return bit != null ? `MR${addr.index}.${bit}` : `MR${addr.index}`;
    case "holding":
      return formatHolding(addr.index, bit);
    case "constant":
      return String(addr.index);
    case "input_reg":
      return bit != null ? `IW${addr.index}.${bit}` : `IW${addr.index}`;
  }
}

/** Prefix that an address has in the notation of the PLC Sim. */
function prefixOf(address: Address): VarPrefix {
  if (address.area === "holding" && address.bit == null) {
    const [timer, counter] = [address.index - TIMER_HR_BASE, address.index - COUNTER_HR_BASE];
    if (timer >= 0 && timer < 512) return timer % 2 ? "T" : "TV";
    if (counter >= 0 && counter < 512) return counter % 2 ? "C" : "CV";
  }
  return areaToPrefix(address.area, address.bit != null);
}

/** A whole number from 0 to 65535, also as 16#FF: an operand of a box. */
export function parseConstant(raw: string): Address | null {
  const text = raw.trim();
  const hex = text.match(/^16#([\da-f]{1,4})$/i);
  const index = hex ? parseInt(hex[1]!, 16) : /^\d{1,5}$/.test(text) ? Number(text) : NaN;
  return index <= 65535 ? { area: "constant", index } : null;
}

/**
 * Parse: I0, Q1, M2, MR5, R10, R1.5, IW4, MW20, TV0, CV3, T0, C1, %I0, and in a
 * project for Siemens %I0.0, %MW10, %DB1.DBW4 and so on.
 */
export function parseVarString(raw: string, controller: Controller = notation): ParsedVar | null {
  if (controller === "siemens") {
    const address = siemensAddress(raw);
    if (!address) return null;
    const { index, bit = null } = address;
    return { prefix: prefixOf(address), index, bit: bit ?? null, address, display: siemensText(address) };
  }
  const s = raw.trim().toUpperCase().replace(/^%/, "");
  // Longest tokens first: TV/CV/MR/IW/MW before T/C/M/I/R.
  const m = s.match(/^(TV|CV|MR|IW|MW|T|C|I|Q|M|R)(\d+)(?:\.(\d+))?$/);
  if (!m) return null;

  let token = m[1] as string;
  if (token === "MW") token = "R";

  const index = Number(m[2]);
  if (!Number.isFinite(index) || index < 0 || index > 65535) return null;

  let bit: number | null = m[3] != null ? Number(m[3]) : null;
  if (bit != null && (bit < 0 || bit > 15)) return null;

  // Timer / counter aliases → holding banks (engine-readable for MOVE).
  if (token === "TV") {
    if (bit != null || index > 255) return null;
    const address = timerValueAddress(index);
    return { prefix: "TV", index, bit: null, address, display: `TV${index}` };
  }
  if (token === "CV") {
    if (bit != null || index > 255) return null;
    const address = counterValueAddress(index);
    return { prefix: "CV", index, bit: null, address, display: `CV${index}` };
  }
  if (token === "T") {
    if (bit != null || index > 255) return null;
    const address = timerDoneAddress(index);
    return { prefix: "T", index, bit: null, address, display: `T${index}` };
  }
  if (token === "C") {
    if (bit != null || index > 255) return null;
    const address = counterDoneAddress(index);
    return { prefix: "C", index, bit: null, address, display: `C${index}` };
  }

  const p = token as VarPrefix;
  if (p !== "I" && p !== "Q" && p !== "M" && p !== "MR" && p !== "R" && p !== "IW") {
    return null;
  }

  // Pure bit areas — no sub-bit addressing.
  if (p === "I" || p === "Q" || p === "M") {
    if (bit != null) return null;
  }

  const address: Address = { area: prefixToArea(p), index };
  if (bit != null) address.bit = bit;

  const display = formatAddress(address);
  return { prefix: p, index, bit, address, display };
}
