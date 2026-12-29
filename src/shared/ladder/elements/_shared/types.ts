/**
 * Shared contracts for ladder instruction packages.
 * One folder per IEC instruction: definition.ts + glyph.svelte.
 */
import { perLanguage, t } from "../../../i18n/index.svelte";
import type { Address, LadderElement } from "../../../types";
import type { Component } from "svelte";

/** Stroke props for IEC bit-logic SVG glyphs. */
export interface GlyphProps {
  strokeIn: string;
  strokeOut: string;
  strokeBody: string;
  fillCoil?: string;
  sw?: number;
}

/** Unified props passed to every instruction glyph. */
export type ElementRenderProps<T extends LadderElement = LadderElement> = GlyphProps & {
  element: T;
  active?: boolean;
};

export type ElementCategory = "bit_logic" | "timer" | "counter" | "math" | "wire";

export type CellClass = "contact" | "coil" | "edge" | "fb" | "wire";

export type ElementType = LadderElement["type"];

export type AddressFormatter = (a: Address) => string;

export interface ElementDefinition<K extends ElementType = ElementType> {
  kind: K;
  category: ElementCategory;
  label: string;
  shortLabel: string;
  help: string;
  cellClass: CellClass;
  create: () => Extract<LadderElement, { type: K }>;
  topLabel: (el: Extract<LadderElement, { type: K }>, fmt: AddressFormatter) => string;
  bottomLabel: (el: Extract<LadderElement, { type: K }>, fmt: AddressFormatter) => string;
}

export type ElementGlyph<K extends ElementType = ElementType> = Component<
  ElementRenderProps<Extract<LadderElement, { type: K }>>
>;

export type RuntimeElementGlyph = Component<ElementRenderProps<LadderElement>>;

export interface RuntimeElementDefinition {
  kind: ElementType;
  category: ElementCategory;
  label: string;
  shortLabel: string;
  help: string;
  cellClass: CellClass;
  create: () => LadderElement;
  topLabel: (el: LadderElement, fmt: AddressFormatter) => string;
  bottomLabel: (el: LadderElement, fmt: AddressFormatter) => string;
}

export interface RegistryEntry {
  def: RuntimeElementDefinition;
  Glyph: RuntimeElementGlyph;
}

export const CATEGORY_TITLES = perLanguage((): Record<ElementCategory, string> => ({
  bit_logic: t("Bit logic"),
  timer: t("Timers"),
  counter: t("Counters"),
  math: t("Math / move / cmp"),
  wire: t("Wire"),
}));

/** Palette order of categories. */
export const CATEGORY_ORDER: ElementCategory[] = [
  "bit_logic",
  "timer",
  "counter",
  "math",
  "wire",
];
