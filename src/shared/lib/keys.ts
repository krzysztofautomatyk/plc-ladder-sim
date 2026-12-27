/**
 * The keys of this computer: which modifier runs a command and how shortcuts
 * are written. macOS, Windows and Linux each get their own conventions.
 */
export type Os = "mac" | "windows" | "linux";

export function detectOs(platform: string): Os {
  if (/Mac|iPhone|iPad/.test(platform)) return "mac";
  return /^Win/.test(platform) ? "windows" : "linux";
}

type KeyMods = Pick<KeyboardEvent, "ctrlKey" | "metaKey" | "altKey">;

export function keysFor(os: Os) {
  const mac = os === "mac";
  const withMod = (key: string) => (mac ? `⌘${key}` : `Ctrl+${key}`);
  const withAlt = (key: string) => (mac ? `⌥${key}` : `Alt+${key}`);
  const withModShift = (key: string) => (mac ? `⇧⌘${key}` : `Ctrl+Shift+${key}`);
  return {
    withMod,
    withAlt,
    withModShift,
    DELETE_KEY: mac ? "⌫" : os === "windows" ? "Del" : "Delete",
    REDO_KEYS: mac ? withModShift("Z") : os === "windows" ? withMod("Y") : withModShift("Z"),
    // Windows closes a program with Alt+F4, which the system handles itself.
    QUIT_KEYS: os === "windows" ? "Alt+F4" : withMod("Q"),
    /**
     * The command modifier is held: ⌘ on a Mac, Ctrl elsewhere. AltGr arrives
     * as Ctrl+Alt on Windows and types characters, so it is not a command.
     */
    isMod: (e: KeyMods) => (mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey && !e.altKey),
    /** A click that adds to the selection. Ctrl+click on a Mac is a right click. */
    isModClick: (e: Pick<MouseEvent, "ctrlKey" | "metaKey">) => (mac ? e.metaKey : e.ctrlKey),
  };
}

const platform = typeof navigator !== "undefined" ? navigator.platform : "";
export const OS = detectOs(platform);
export const {
  withMod,
  withAlt,
  withModShift,
  DELETE_KEY,
  REDO_KEYS,
  QUIT_KEYS,
  isMod,
  isModClick,
} = keysFor(OS);

/**
 * Keys the web view would take for itself (reload, print, caret browsing…).
 * In the desktop window a reload throws away the work that is not saved.
 */
export function isBrowserKey(e: KeyMods & Pick<KeyboardEvent, "key">): boolean {
  if (e.key === "F5" || e.key === "F3" || e.key === "F7") return true;
  return isMod(e) && ["r", "p", "g", "f", "j", "u"].includes(e.key.toLowerCase());
}

/** The key goes into a text box and must not run a command. */
export function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el?.closest?.("input, textarea, select, [contenteditable]:not([contenteditable=false])");
}
