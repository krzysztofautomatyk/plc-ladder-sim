/** Addresses that are worth watching in an element, each once and in reading order. */
import type { LadderElement } from "../../../shared/types";
import { formatAddress } from "../../../shared/ladder/address/addressFormat";
import { simulationFields } from "../../../shared/ladder/simulation";

/** For a timer: measured time, its bit, the output and the reset. */
export function watchAddresses(elements: LadderElement[]): string[] {
  return [...new Set(elements.flatMap((el) => simulationFields(el).map((f) => formatAddress(f.address))))];
}
