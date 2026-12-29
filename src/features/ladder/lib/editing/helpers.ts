/** Types and small functions that the layers of the editor share. */
import { t } from "../../../../shared/i18n/index.svelte";
import type { PaletteKind } from "../../../../shared/types";

/** Larger commands with a window of their own. */
export type LadderDialog = "replace" | "templates" | "copies";

export type SelectMode = "single" | "toggle";

export interface LadderDrag {
  /** Elements that are moved, or nothing when an instruction is inserted. */
  ids: string[];
  kind: PaletteKind | null;
  label: string;
  /** Fits only on the output rail. */
  coil: boolean;
  /** Holds a parallel group, which cannot go into a branch. */
  group: boolean;
}

export const DRAG_THRESHOLD = 5;

/** Distance from the edge of the canvas at which it scrolls while dragging. */
export const SCROLL_EDGE = 48;

export const counted = (n: number, one: string, few: string, many: string) => {
  const few34 = n % 10 >= 2 && n % 10 <= 4 && !(n % 100 >= 12 && n % 100 <= 14);
  return `${n} ${n === 1 ? one : few34 ? few : many}`;
};

export const elementsText = (n: number) => counted(n, t("element"), t("elementy"), t("elementów"));

export const networksText = (n: number) => counted(n, t("sieć"), t("sieci"), t("sieci"));

/** The release of a drag is also a click on whatever lies under the pointer. */
export function swallowClick() {
  const swallow = (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
  };
  window.addEventListener("click", swallow, { capture: true, once: true });
  setTimeout(() => window.removeEventListener("click", swallow, true), 0);
}
