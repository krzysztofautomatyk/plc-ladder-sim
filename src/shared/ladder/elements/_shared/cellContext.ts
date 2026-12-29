/** Lets a function block offer its values for editing without knowing the editor. */
import { getContext, setContext, type Component } from "svelte";
import type { LadderElement } from "../../../types";

export interface CellEdit {
  readonly element: LadderElement;
  /** Values can be typed on the diagram. */
  readonly editable: boolean;
  /** The value that is typed right now. */
  readonly field: string | null;
  /** Power reaches the element, and leaves it. */
  readonly powerIn: boolean;
  readonly powerOut: boolean;
  start: (field: string) => void;
  /** The box in which the value is typed. */
  readonly input: Component<{ element: LadderElement; field: string }>;
}

const KEY = Symbol("ladder cell");

export const provideCell = (cell: CellEdit) => setContext(KEY, cell);
/** Undefined in the toolbar and in previews. */
export const useCell = () => getContext<CellEdit | undefined>(KEY);
