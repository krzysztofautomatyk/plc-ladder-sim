/**
 * Giving ladder elements other addresses: the one implementation behind replacing
 * an address, copies with shifted addresses, templates and pasted timers.
 *
 * Contacts and blocks read a timer or counter at a register of its bank (T0, TV0).
 * Such an address follows the number of the block and not the map of registers.
 */
import type { Address, LadderElement, Rung, RungNode } from "../../../shared/lib/types";
import {
  COUNTER_HR_BASE,
  counterDoneAddress,
  counterValueAddress,
  TIMER_HR_BASE,
  timerDoneAddress,
  timerValueAddress,
} from "./addressFormat";
import { COIL_TYPES, fieldsOf } from "./elementFields";
import { rungElements } from "./ladderPlace";

export interface AddressMap {
  /** For every address outside the banks; may differ by bit. */
  address?: (a: Address) => Address;
  timer?: (n: number) => number;
  counter?: (n: number) => number;
}

export interface BankAddress {
  kind: "timer" | "counter";
  number: number;
  /** The time or the count, not the done bit. */
  value: boolean;
}

/** Timer or counter that an address belongs to. */
export function bankOf(a: Address): BankAddress | null {
  if (a.area !== "holding") return null;
  for (const [kind, base] of [["timer", TIMER_HR_BASE], ["counter", COUNTER_HR_BASE]] as const) {
    const at = a.index - base;
    if (at >= 0 && at < 512) return { kind, number: at >> 1, value: at % 2 === 0 };
  }
  return null;
}

export function mapAddress(a: Address, map: AddressMap): Address {
  const bank = bankOf(a);
  if (!bank) return map.address?.(a) ?? a;
  const n = map[bank.kind]?.(bank.number) ?? bank.number;
  if (n === bank.number) return a;
  if (bank.kind === "timer") return bank.value ? timerValueAddress(n) : timerDoneAddress(n);
  return bank.value ? counterValueAddress(n) : counterDoneAddress(n);
}

export function mapElement(el: LadderElement, map: AddressMap): LadderElement {
  const out = { ...el } as unknown as Record<string, unknown>;
  for (const { key, kind } of fieldsOf(el.type)) {
    const value = out[key];
    if (value == null) continue;
    if (kind === "bit" || kind === "word") out[key] = mapAddress(value as Address, map);
    else if (kind === "timer" || kind === "counter") out[key] = map[kind]?.(value as number) ?? value;
  }
  return out as unknown as LadderElement;
}

/** The same networks with another element in place of each one. */
export function mapRungs(rungs: Rung[], change: (el: LadderElement) => LadderElement): Rung[] {
  const node = (n: RungNode): RungNode =>
    n.type === "parallel" ? { ...n, branches: n.branches.map((b) => b.map(change)) } : change(n);
  return rungs.map((r) => ({
    ...r,
    or_branches: (r.or_branches ?? []).map((b) => b.map(change)),
    elements: r.elements.map(node),
  }));
}

/** Addresses that an element writes. */
export function writesOf(el: LadderElement): Address[] {
  if ((COIL_TYPES as readonly string[]).includes(el.type)) return "address" in el ? [el.address] : [];
  if (el.type === "math" || el.type === "move") return [el.dest];
  return "done_address" in el && el.done_address ? [el.done_address] : [];
}

/** Area and index, without the bit of a register. */
export const wordKey = (a: Address): string => `${a.area}:${a.index}`;

/** One address that a piece of ladder works on, with all its uses. */
export interface Operand {
  key: string;
  address: Address;
  kind: "bit" | "word";
  written: boolean;
}

/** Each address once, in reading order. Timers and counters have their own numbers. */
export function operandsOf(rungs: Rung[]): Operand[] {
  const found = new Map<string, Operand>();
  for (const el of rungs.flatMap(rungElements)) {
    const written = new Set(writesOf(el).map(wordKey));
    for (const { key: field, kind } of fieldsOf(el.type)) {
      const a = (el as unknown as Record<string, unknown>)[field] as Address | null | undefined;
      if ((kind !== "bit" && kind !== "word") || !a || bankOf(a)) continue;
      const key = wordKey(a);
      const old = found.get(key);
      found.set(key, {
        key,
        address: { area: a.area, index: a.index },
        kind: old?.kind === "word" || kind === "word" || a.bit != null ? "word" : "bit",
        written: old?.written || written.has(key),
      });
    }
  }
  return [...found.values()];
}
