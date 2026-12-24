/**
 * Instance numbers for newly inserted timers and counters. TON, TOF and RTO
 * share one pool, CTU and CTD another. Every number in the program is taken,
 * also in disabled networks, OR branches and parallel groups.
 *
 * The result can exceed the allocation (256 when 0-255 are taken); the existing
 * range check rejects it.
 */
import type { LadderElement, LadderProgram } from "../../../shared/lib/types";

function allElements(program: LadderProgram): LadderElement[] {
  return program.rungs.flatMap((rung) => [
    ...rung.elements.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n])),
    ...(rung.or_branches ?? []).flat(),
  ]);
}

function firstFree(taken: number[]): number {
  const used = new Set(taken);
  let n = 0;
  while (used.has(n)) n += 1;
  return n;
}

/** A copy of a timer or counter with the first free number; others as they are. */
export function withFreeInstanceNumber(
  element: LadderElement,
  program: LadderProgram
): LadderElement {
  switch (element.type) {
    case "ton":
    case "tof":
    case "rto": {
      const taken = allElements(program).flatMap((e) =>
        "timer_index" in e ? [e.timer_index] : []
      );
      return { ...element, timer_index: firstFree(taken) };
    }
    case "ctu":
    case "ctd": {
      const taken = allElements(program).flatMap((e) =>
        "counter_index" in e ? [e.counter_index] : []
      );
      return { ...element, counter_index: firstFree(taken) };
    }
    default:
      return element;
  }
}
