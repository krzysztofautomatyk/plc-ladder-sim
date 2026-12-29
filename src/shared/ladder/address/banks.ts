/** Registers that belong to timers and counters. */
import type { Address } from "../../types";
import { COUNTER_HR_BASE, TIMER_HR_BASE } from "./addressFormat";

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
