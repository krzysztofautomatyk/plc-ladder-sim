/**
 * What a field accepts while a person types. A rule refuses a text that no
 * further typing can turn into a good value. A text that is only unfinished
 * passes; the form checks it when it takes the value.
 */

import { t } from "../i18n/index.svelte";

/** `head` is the text up to the caret: an edit in the middle passes when its beginning is good. */
export type Accepts = (text: string, head: string) => boolean;

export interface TypingRule {
  accepts: Accepts;
  /** Changes the typed or pasted part first, e.g. to small letters. */
  clean?: (part: string) => string;
  /** A value that ends with a lone 0: the next digit takes the place of that 0. */
  zero?: RegExp;
}

/** For values with a structure, where the end is often right again after more typing. */
export function fromStart(possible: (text: string) => boolean): Accepts {
  return (text, head) => possible(text) || (head !== text && possible(head));
}

/** Whole numbers. */
export function numberRule(min: number, max: number): TypingRule {
  return {
    accepts: (text) =>
      text === "" ||
      (/^\d+$/.test(text) &&
        text.length <= String(max).length &&
        Number(text) <= max &&
        // With a lowest value above 0 a leading 0 leads nowhere.
        (min <= 0 || !text.startsWith("0"))),
    zero: /^0+$/,
  };
}

/** The finished number, or null when the text is empty or out of range. */
export function wholeNumber(text: string, min: number, max: number): number | null {
  const n = Number(text);
  return /^\d+$/.test(text) && n >= min && n <= max ? n : null;
}

export const rangeText = (min: number, max: number) =>
  min === max ? t("Tu może być tylko {0}.", min) : t("Liczba całkowita od {0} do {1}.", min, max);

/** Program version: up to four numbers with dots, e.g. 1.0.0. */
export const VERSION_RULE: TypingRule = {
  accepts: fromStart((text) => /^(\d{1,5}(\.\d{1,5}){0,3}|\d{1,5}(\.\d{1,5}){0,2}\.)?$/.test(text)),
};

/** Name of an MCP client: the server knows small letters, digits, _ and - only. */
export const CLIENT_NAME_RULE: TypingRule = {
  accepts: (text) => /^[a-z0-9_-]{0,32}$/.test(text),
  clean: (part) => part.toLowerCase(),
};
