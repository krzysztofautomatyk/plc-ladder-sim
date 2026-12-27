/** Addresses that are worth watching in an element, each once and in reading order. */
import type { LadderElement } from "../../../shared/lib/types";
import { formatAddress } from "./addressFormat";
import { simulationFields } from "./simulation";

/** For a timer: measured time, its bit, the output and the reset. */
export function watchAddresses(elements: LadderElement[]): string[] {
  return [...new Set(elements.flatMap((el) => simulationFields(el).map((f) => formatAddress(f.address))))];
}
