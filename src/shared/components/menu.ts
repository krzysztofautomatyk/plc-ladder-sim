/** What a menu shows, whichever way it is opened: menu bar, right click or a button. */
import type { IconName } from "./Icon.svelte";

export interface MenuItem {
  label: string;
  run: () => unknown;
  icon?: IconName;
  keys?: string;
  title?: string;
  disabled?: boolean;
  danger?: boolean;
  /** One of a few choices, or a switch; the current one has a mark. */
  checked?: boolean;
}
export interface MenuSection {
  title?: string;
  items: MenuItem[];
}
export interface MenuRequest {
  x: number;
  y: number;
  label: string;
  sections: MenuSection[];
}

/** The place that a key moves to among `count` items, or `null` when the key does not walk. */
export function walk(key: string, at: number, count: number): number | null {
  if (!count) return null;
  if (key === "ArrowDown") return (at + 1) % count;
  if (key === "ArrowUp") return at <= 0 ? count - 1 : at - 1;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return null;
}

/** `start`, moved so that a box of `size` stays inside `limit`. */
export function inside(start: number, size: number, limit: number, margin = 6): number {
  return Math.max(margin, Math.min(start, limit - size - margin));
}
