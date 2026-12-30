/**
 * Keys of a row of tabs: ← and → go to the next one and around the end, Home and End to the first and the last.
 * Only the open tab takes part in Tab, so the whole row is one stop.
 */
export function tabTarget(key: string, index: number, count: number): number | null {
  if (count < 1) return null;
  if (key === "ArrowLeft") return (index - 1 + count) % count;
  if (key === "ArrowRight") return (index + 1) % count;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return null;
}

/** For `onkeydown` of the row. Opens the tab that the key goes to and puts the focus on it. */
export function onTabKey(e: KeyboardEvent, open: (index: number) => void): void {
  const from = e.target as HTMLElement;
  if (from.getAttribute("role") !== "tab" || e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
  const tabs = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role="tab"]')];
  const to = tabTarget(e.key, tabs.indexOf(from), tabs.length);
  if (to === null) return;
  e.preventDefault();
  e.stopPropagation();
  open(to);
  tabs[to]?.focus();
}
