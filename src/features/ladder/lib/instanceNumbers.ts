/**
 * Instance numbers of timers and counters: assigned to new ones and checked
 * when one is typed by hand. TON, TOF and RTO share one pool, CTU and CTD another. Every number in the program is taken,
 * also in disabled networks, OR branches and parallel groups.
 *
 * The result can exceed the allocation (256 when 0-255 are taken); the existing
 * range check rejects it.
 */
import type { LadderElement, LadderProgram, Rung } from "../../../shared/lib/types";

function rungElements(rung: Rung): LadderElement[] {
  return [
    ...rung.elements.flatMap((n) => (n.type === "parallel" ? n.branches.flat() : [n])),
    ...(rung.or_branches ?? []).flat(),
  ];
}

const timerNumber = (e: LadderElement) => ("timer_index" in e ? e.timer_index : null);
const counterNumber = (e: LadderElement) => ("counter_index" in e ? e.counter_index : null);

function takenNumbers(
  program: LadderProgram,
  numberOf: (e: LadderElement) => number | null
): number[] {
  return program.rungs.flatMap(rungElements).flatMap((e) => numberOf(e) ?? []);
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
    case "rto":
      return { ...element, timer_index: firstFree(takenNumbers(program, timerNumber)) };
    case "ctu":
    case "ctd":
      return { ...element, counter_index: firstFree(takenNumbers(program, counterNumber)) };
    default:
      return element;
  }
}

/**
 * Why `element` cannot take timer or counter `number`: another element already
 * has it. The compiler would refuse such a program. Null when the number is free.
 */
export function instanceNumberError(
  element: LadderElement,
  number: number,
  program: LadderProgram
): string | null {
  const isTimer = timerNumber(element) !== null;
  const numberOf = isTimer ? timerNumber : counterNumber;
  for (const [network, rung] of program.rungs.entries()) {
    const owner = rungElements(rung).find((e) => e.id !== element.id && numberOf(e) === number);
    if (owner) {
      const name = isTimer ? `Timer T${number}` : `Counter C${number}`;
      const free = `${isTimer ? "T" : "C"}${firstFree(takenNumbers(program, numberOf))}`;
      return `${name} is already used in network ${network} by element ${owner.id}. First free: ${free}.`;
    }
  }
  return null;
}
