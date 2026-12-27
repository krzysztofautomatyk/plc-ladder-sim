/**
 * Interactive simulation/force helpers for the ladder editor.
 * One element click maps to process-image addresses that the backend force
 * registry can override without touching the underlying program state.
 */
import type {
  Address,
  ForceRecord,
  LadderElement,
  MemArea,
} from "../../../shared/lib/types";
import {
  counterDoneAddress,
  counterValueAddress,
  formatAddress,
  timerDoneAddress,
  timerValueAddress,
} from "./addressFormat";

export interface SimulationField {
  key: string;
  label: string;
  address: Address;
  /** A word whose useful state is 0/1 (timer/counter Q). */
  bitLike?: boolean;
}

export interface ForceTarget {
  area: MemArea;
  index: number;
  bit: number | null;
}

export function isBitAddress(address: Address): boolean {
  return (
    address.area === "discrete" ||
    address.area === "coil" ||
    address.area === "memory_bit" ||
    address.bit != null
  );
}

export function fieldIsBitLike(field: SimulationField): boolean {
  return field.bitLike === true || isBitAddress(field.address);
}

export function forceTarget(address: Address): ForceTarget {
  const word =
    address.area === "holding" ||
    address.area === "input_reg" ||
    address.area === "memory_word";
  return {
    area: address.area,
    index: address.index,
    bit: word ? (address.bit ?? null) : null,
  };
}

export function forceMatchesTarget(force: ForceRecord, target: ForceTarget): boolean {
  return (
    force.area === target.area &&
    force.index === target.index &&
    (force.bit ?? null) === target.bit
  );
}

export function forceForAddress(
  forces: ForceRecord[],
  address: Address,
): ForceRecord | undefined {
  const target = forceTarget(address);
  return forces.find((f) => forceMatchesTarget(f, target));
}

export function simulationFields(el: LadderElement): SimulationField[] {
  switch (el.type) {
    case "contact_no":
    case "contact_nc":
    case "contact_rising":
    case "contact_falling":
      return [{ key: "address", label: "Wejście", address: el.address }];
    case "coil":
    case "coil_negated":
    case "coil_set":
    case "coil_reset":
      return [{ key: "address", label: "Wyjście", address: el.address }];
    case "math":
      return [
        { key: "a", label: "A", address: el.a },
        { key: "b", label: "B", address: el.b },
        { key: "dest", label: "Wynik", address: el.dest },
      ];
    case "move":
      return [
        { key: "source", label: "Źródło", address: el.source },
        { key: "dest", label: "Cel", address: el.dest },
      ];
    case "compare":
      return [
        { key: "a", label: "A", address: el.a },
        { key: "b", label: "B", address: el.b },
      ];
    case "ton":
    case "tof":
    case "rto": {
      const fields: SimulationField[] = [
        { key: "et", label: "ET", address: timerValueAddress(el.timer_index) },
        {
          key: "q",
          label: "Q",
          address: timerDoneAddress(el.timer_index),
          bitLike: true,
        },
      ];
      if (el.done_address) {
        fields.push({
          key: "done",
          label: "→",
          address: el.done_address,
          bitLike: isBitAddress(el.done_address),
        });
      }
      if (el.type === "rto" && el.reset_address) {
        fields.push({
          key: "reset",
          label: "R",
          address: el.reset_address,
          bitLike: isBitAddress(el.reset_address),
        });
      }
      return fields;
    }
    case "ctu":
    case "ctd": {
      const fields: SimulationField[] = [
        { key: "cv", label: "CV", address: counterValueAddress(el.counter_index) },
        {
          key: "q",
          label: "Q",
          address: counterDoneAddress(el.counter_index),
          bitLike: true,
        },
      ];
      if (el.done_address) {
        fields.push({
          key: "done",
          label: "→",
          address: el.done_address,
          bitLike: isBitAddress(el.done_address),
        });
      }
      if (el.type === "ctu" && el.reset_address) {
        fields.push({
          key: "reset",
          label: "R",
          address: el.reset_address,
          bitLike: isBitAddress(el.reset_address),
        });
      }
      if (el.type === "ctd" && el.load_address) {
        fields.push({
          key: "load",
          label: "LD",
          address: el.load_address,
          bitLike: isBitAddress(el.load_address),
        });
      }
      return fields;
    }
    case "wire":
      return [];
  }
}

/** Contact/coil with a bit address: a click toggles its force directly. */
export function quickBitField(el: LadderElement): SimulationField | null {
  const types = [
    "contact_no",
    "contact_nc",
    "contact_rising",
    "contact_falling",
    "coil",
    "coil_negated",
    "coil_set",
    "coil_reset",
  ];
  if (!types.includes(el.type)) return null;
  const field = simulationFields(el)[0];
  if (!field || !fieldIsBitLike(field)) return null;
  return field;
}

export function elementForceMatches(el: LadderElement, forces: ForceRecord[]): ForceRecord[] {
  const seen = new Set<string>();
  const out: ForceRecord[] = [];
  for (const field of simulationFields(el)) {
    const target = forceTarget(field.address);
    const key = `${target.area}:${target.index}:${target.bit ?? "w"}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const match = forces.find((f) => forceMatchesTarget(f, target));
    if (match) out.push(match);
  }
  return out;
}

export function elementIsForced(el: LadderElement, forces: ForceRecord[]): boolean {
  return elementForceMatches(el, forces).length > 0;
}

export function describeField(field: SimulationField): string {
  return formatAddress(field.address);
}
