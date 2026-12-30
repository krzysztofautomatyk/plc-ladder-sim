/**
 * Interactive simulation/force helpers for the ladder editor.
 * One element click maps to process-image addresses that the backend force
 * registry can override without touching the underlying program state.
 */
import { t } from "../i18n/index.svelte";
import type {
  Address,
  ForceRecord,
  LadderElement,
  MemArea,
  NumType,
} from "../types";
import {
  counterDoneAddress,
  counterValueAddress,
  formatAddress,
  timerDoneAddress,
  timerValueAddress,
} from "./address/addressFormat";
import { fieldsOf } from "./elementFields";
import { isDouble, secondWord, typeOfField } from "./numberTypes";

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

/** A number: one register, or two for 32 bits. A constant cannot be forced. */
function numberFields(key: string, label: string, address: Address, type: NumType = "word"): SimulationField[] {
  if (address.area === "constant") return [];
  if (!isDouble(type)) return [{ key, label, address }];
  return [
    { key, label: t("{0}, górne słowo", label), address },
    { key: `${key}:low`, label: t("{0}, dolne słowo", label), address: secondWord(address) },
  ];
}

function bitField(key: string, label: string, address: Address | null | undefined): SimulationField[] {
  return address ? [{ key, label, address, bitLike: isBitAddress(address) }] : [];
}

const timerFields = (n: number): SimulationField[] => [
  { key: "et", label: "ET", address: timerValueAddress(n) },
  { key: "q", label: "Q", address: timerDoneAddress(n), bitLike: true },
];

const counterFields = (n: number): SimulationField[] => [
  { key: "cv", label: "CV", address: counterValueAddress(n) },
  { key: "q", label: "Q", address: counterDoneAddress(n), bitLike: true },
];

export function simulationFields(el: LadderElement): SimulationField[] {
  switch (el.type) {
    case "contact_no":
    case "contact_nc":
    case "contact_rising":
    case "contact_falling":
      return [{ key: "address", label: t("Wejście"), address: el.address }];
    case "coil":
    case "coil_negated":
    case "coil_set":
    case "coil_reset":
      return [{ key: "address", label: t("Wyjście"), address: el.address }];
    case "math":
      return [
        ...numberFields("a", "A", el.a, el.data_type),
        ...numberFields("b", "B", el.b, el.data_type),
        ...numberFields("dest", t("Wynik"), el.dest, el.data_type),
      ];
    case "move":
      return [
        ...numberFields("source", t("Źródło"), el.source, el.data_type),
        ...numberFields("dest", t("Cel"), el.dest, el.data_type),
      ];
    case "compare":
      return [
        ...numberFields("a", "A", el.a, el.data_type),
        ...numberFields("b", "B", el.b, el.data_type),
      ];
    case "convert":
      return [
        ...numberFields("source", t("Źródło"), el.source, el.from),
        ...numberFields("dest", t("Cel"), el.dest, el.to),
      ];
    case "ton":
    case "tof":
    case "tp":
      return [...timerFields(el.timer_index), ...bitField("done", "→", el.done_address)];
    case "rto":
      return [
        ...timerFields(el.timer_index),
        ...bitField("done", "→", el.done_address),
        ...bitField("reset", "R", el.reset_address),
      ];
    case "ctu":
      return [
        ...counterFields(el.counter_index),
        ...bitField("done", "→", el.done_address),
        ...bitField("reset", "R", el.reset_address),
      ];
    case "ctd":
      return [
        ...counterFields(el.counter_index),
        ...bitField("done", "→", el.done_address),
        ...bitField("load", "LD", el.load_address),
      ];
    case "ctud":
      return [
        ...counterFields(el.counter_index),
        ...bitField("down", "CD", el.down_address),
        ...bitField("reset", "R", el.reset_address),
        ...bitField("load", "LD", el.load_address),
        ...bitField("done", "QU →", el.done_address),
        ...bitField("zero", "QD →", el.zero_address),
      ];
    case "bistable":
      return [
        ...bitField("address", "Q", el.address),
        ...bitField("other_address", el.op === "sr" ? "R1" : "S1", el.other_address),
      ];
    case "function":
      return fieldsOf(el).flatMap(({ key, label, kind }) => {
        const address = (el as unknown as Record<string, Address | null | undefined>)[key];
        if (!address) return [];
        return kind === "bit" ? bitField(key, label, address) : numberFields(key, label, address, typeOfField(el, key));
      });
    case "edge":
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
