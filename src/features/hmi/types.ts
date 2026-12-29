/** The visualization of a project, as `src-tauri/src/s7/scene.rs` reads and checks it. */

/** While `when` holds, a layer of a symbol or the whole item looks different. */
export interface Look {
  fill?: string;
  stroke?: string;
  text?: string;
  opacity?: number;
  hide?: boolean;
  blink?: boolean;
  turn?: number;
  dx?: number;
  dy?: number;
}

export interface Rule extends Look {
  /** Id of an element in the SVG; empty is the whole item. */
  layer?: string;
  when: string;
}

export interface HmiSymbol {
  id: string;
  name?: string;
  w: number;
  h: number;
  svg: string;
  /** Places like `{on}` in the rules, which every item fills by itself. */
  params?: string[];
  rules?: Rule[];
}

export type Do = "hold" | "toggle" | "set" | "screen" | "launch" | "apply";

export interface Action {
  do: Do;
  to?: string;
  value?: string;
}

export type ItemKind = "symbol" | "text" | "value" | "track" | "signals";

/** A signal in a group. */
export interface Mark {
  /** As conditions write it: `"Tag"`. */
  to: string;
  /** The other channel of the same device. */
  second?: string;
  label?: string;
  /** When the user has said that it is about safety, and its address then: `2026-01-31 %I1.2`. */
  confirmed?: string;
}

export interface HmiItem {
  id: string;
  kind: ItemKind;
  name?: string;
  x: number;
  y: number;
  w?: number;
  h?: number;
  turn?: number;
  rules?: Rule[];
  action?: Action;
  // symbol
  use?: string;
  with?: Record<string, string>;
  drive?: string;
  label?: string;
  // text and value
  text?: string;
  size?: number;
  color?: string;
  align?: "start" | "middle" | "end" | "";
  value?: string;
  unit?: string;
  decimals?: number;
  // track
  track?: string;
  points?: [number, number][];
  width?: number;
  carrier?: string;
  // signals
  signals?: Mark[];
  columns?: number;
  /** Placed by the map or an AI client, and not approved by the user yet. */
  proposed?: boolean;
}

export interface HmiScreen {
  id: string;
  name?: string;
  width: number;
  height: number;
  back?: string;
  items?: HmiItem[];
}

export interface Hmi {
  format: number;
  name?: string;
  symbols?: HmiSymbol[];
  screens?: HmiScreen[];
}
