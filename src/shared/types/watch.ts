/** Watch tables and the panel that shows them. */

import type { ValueFormat } from "../lib/valueFormat";

export type WatchDock = "docked" | "floating" | "hidden";

export type WatchColumns = 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10;
export type WatchAccess = "ro" | "rw";
export type WatchColorCondition = "always" | "on" | "off";
/** How clicking a read/write bit works in the watch table. */
export type WatchWriteMode = "toggle" | "hold1" | "hold0";
/** Watch table screen: full editing or clean working view. */
export type WatchViewMode = "edit" | "work";

/** One named colour of a Watch/Force table: cell background + text colour. */
export interface WatchColor {
  id: string;
  name: string;
  background: string;
  foreground: string;
}

/**
 * Single source of truth for one variable slot in a Watch/Force table. A tag id
 * keeps the reference stable when the tag is renamed or moved in memory.
 */
export interface WatchItem {
  id: string;
  /** Canonical address (I0, Q4, M12, R20, MR3, IW0, TV0, CV0 …). */
  address: string;
  /** Stable PLC tag reference; address is the fallback for raw addresses. */
  tagId?: string;
  /** Access in this watch table: read only or read/write (force allowed). */
  access?: WatchAccess;
  /** Palette colour id used for this cell. */
  colorId?: string | null;
  /** When the cell colour applies: value on/1, off/0 or always. */
  colorWhen?: WatchColorCondition;
  /** Read/write bit behaviour: click toggles, or press-and-hold writes 1/0. */
  writeMode?: WatchWriteMode;
  /** How a register is shown; decimal without it. */
  format?: ValueFormat;
  /** Register: a slider in the cell. */
  slider?: boolean;
  /** Register: the least and the greatest value that may be written from this table; 0 and 65535 without them. */
  min?: number;
  max?: number;
}

export interface WatchSection {
  id: string;
  name: string;
  items: WatchItem[];
  /** Section content hidden (Pokaż/Ukryj); the header remains visible. */
  collapsed?: boolean;
}

/** Top-level project definition shown under "Watch / Force tables". */
export interface WatchTable {
  id: string;
  name: string;
  columns: WatchColumns;
  /** Column widths in pixels; one entry per visible column. */
  columnWidths: number[];
  sections: WatchSection[];
  /** Per-table colour palette (16 defaults when omitted). */
  colors?: WatchColor[];
}
