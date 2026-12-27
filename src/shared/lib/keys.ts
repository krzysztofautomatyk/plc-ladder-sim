/** Names of keys as they are printed on the keyboard of this computer. */
const mac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** "⌘C" on a Mac, "Ctrl+C" elsewhere. */
export const withMod = (key: string) => (mac ? `⌘${key}` : `Ctrl+${key}`);
export const withAlt = (key: string) => (mac ? `⌥${key}` : `Alt+${key}`);
export const withModShift = (key: string) => (mac ? `⇧⌘${key}` : `Ctrl+Shift+${key}`);
export const DELETE_KEY = mac ? "⌫" : "Del";

/** The key goes into a text box and must not run a command. */
export function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el?.closest?.("input, textarea, select, [contenteditable]:not([contenteditable=false])");
}
