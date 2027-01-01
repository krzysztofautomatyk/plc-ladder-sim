/**
 * Shortcuts of the window: what they are on each system, how a pressed key is read and written, and what cannot be one.
 * A combination is kept as text, for example `Ctrl+Shift+S` or `Shift+Meta+Z`; `Meta` is ⌘ on a Mac.
 */
import type { Os } from "./keys";

const MODS = ["Ctrl", "Alt", "Shift", "Meta"] as const;
const MAC_MODS: Record<string, string> = { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Meta: "⌘" };
const KEY_NAMES: Record<string, string> = { ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" };
const NO_KEY = ["Control", "Alt", "AltGraph", "Shift", "Meta", "OS", "CapsLock", "Dead", "Process", "Unidentified"];

/** The same on every system: Ctrl, and ⌘ on a Mac. */
const mod = (key: string, shift = false): Record<Os, string[]> => ({
  mac: [`${shift ? "Shift+" : ""}Meta+${key}`],
  windows: [`Ctrl+${shift ? "Shift+" : ""}${key}`],
  linux: [`Ctrl+${shift ? "Shift+" : ""}${key}`],
});
const none: Record<Os, string[]> = { mac: [], windows: [], linux: [] };

/** The first one is shown; the others work as well until the user chooses an own one. */
export const DEFAULTS = {
  new: mod("N"),
  open: mod("O"),
  save: mod("S"),
  saveAs: mod("S", true),
  undo: mod("Z"),
  redo: { mac: ["Shift+Meta+Z"], windows: ["Ctrl+Y", "Ctrl+Shift+Z"], linux: ["Ctrl+Shift+Z", "Ctrl+Y"] },
  // F5 as in Visual Studio and CODESYS, ⌘R as in Xcode: on a Mac the F keys need Fn.
  start: { mac: ["Meta+R"], windows: ["F5"], linux: ["F5"] },
  stop: { mac: ["Shift+Meta+R"], windows: ["Shift+F5"], linux: ["Shift+F5"] },
  watch: mod("W", true),
  modbus: mod("M", true),
  mcp: mod("A", true),
  map: mod("K", true),
  diagnostics: mod("G", true),
  transfer: mod("X", true),
  github: mod("H", true),
  // As in TIA Portal: a new network and compiling the block. ⌘R starts the simulation, so on a Mac it is Ctrl as well.
  network: { mac: ["Ctrl+R"], windows: ["Ctrl+R"], linux: ["Ctrl+R"] },
  apply: mod("B"),
  applyAll: none,
  // Loads another project, so it has no key that could be pressed by mistake.
  demo: none,
  help: { mac: ["F1"], windows: ["F1"], linux: ["F1"] },
  search: mod("F"),
  replace: mod("F", true),
  reopenTab: mod("T", true),
  settings: mod(","),
  shortcuts: none,
  larger: { mac: ["Meta+=", "Shift+Meta++", "Meta++"], windows: ["Ctrl+=", "Ctrl+Shift++", "Ctrl++"], linux: ["Ctrl+=", "Ctrl+Shift++", "Ctrl++"] },
  smaller: mod("-"),
  usual: mod("0"),
} satisfies Record<string, Record<Os, string[]>>;

export type CommandId = keyof typeof DEFAULTS;
/** What the user changed; an empty text is a command without a shortcut. */
export type Changes = Partial<Record<CommandId, string>>;

type Pressed = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey"> &
  Partial<Pick<KeyboardEvent, "getModifierState">>;

/** The pressed combination, or `null` for a modifier alone and for AltGr, which types characters. */
export function comboOf(e: Pressed): string | null {
  if (NO_KEY.includes(e.key) && !(e.key === "Dead" && /^Key/.test(e.code))) return null;
  if (e.getModifierState?.("AltGraph")) return null;
  // Alt and other alphabets change the character, but not the place of the key.
  const place = /^(?:Key|Digit)(.)$/.exec(e.code)?.[1];
  const key = /^[a-z0-9]$/i.test(e.key) ? e.key.toUpperCase() : (place ?? (e.key === " " ? "Space" : e.key));
  const held = [e.ctrlKey, e.altKey, e.shiftKey, e.metaKey];
  return [...MODS.filter((_, i) => held[i]), key].join("+");
}

/** Modifiers and the key; the key itself can be `+`. */
function parts(combo: string): { mods: string[]; key: string } {
  const mods: string[] = [];
  let rest = combo;
  for (const name of MODS) {
    if (!rest.startsWith(`${name}+`)) continue;
    mods.push(name);
    rest = rest.slice(name.length + 1);
  }
  return { mods, key: rest };
}

/** As the system writes it: `⇧⌘S` on a Mac, `Ctrl+Shift+S` elsewhere. */
export function writeCombo(combo: string, os: Os): string {
  const { mods, key } = parts(combo);
  const name = KEY_NAMES[key] ?? key;
  if (os === "mac") return mods.map((m) => MAC_MODS[m]).join("") + name;
  return [...mods.map((m) => (m === "Meta" ? "Win" : m)), name].join("+");
}

/** Clipboard and selection, the keys of the ladder editor, and what the system takes for itself. */
const TAKEN: Record<Os, string[]> = {
  mac: ["Meta+Q", "Meta+W", "Meta+H", "Alt+Meta+H", "Meta+M", "Ctrl+Meta+F", "Meta+Space", "Ctrl+Space", "Meta+Tab", "Shift+Meta+Tab"],
  windows: ["Alt+F4", "Alt+Tab", "Alt+Shift+Tab", "Alt+Space", "Ctrl+Alt+Delete", "Ctrl+Shift+Escape"],
  linux: ["Alt+F4", "Alt+Tab", "Alt+Shift+Tab", "Alt+Space", "Ctrl+Q"],
};

/** Why this cannot be a shortcut: it would type text or belongs to something else already. */
export function refused(combo: string, os: Os): "modifier" | "taken" | null {
  const { mods, key } = parts(combo);
  const own = mods.filter((m) => m !== "Shift");
  const functionKey = /^F([1-9]|1\d|2[0-4])$/.test(key);
  // Alt with a letter types a character on a Mac, Ctrl+Alt does it on Windows.
  const types = os === "mac" ? own.join() === "Alt" : own.join() === "Ctrl,Alt";
  if (!functionKey && (!own.length || types)) return "modifier";
  const command = os === "mac" ? "Meta" : "Ctrl";
  const edits = ["A", "C", "D", "V", "X", "[", "]"].map((k) => `${command}+${k}`);
  const copies = os === "mac" ? "Shift+Meta+D" : "Ctrl+Shift+D";
  if ([...edits, copies, "F2", ...TAKEN[os]].includes(combo)) return "taken";
  if (os !== "mac" && mods.includes("Meta")) return "taken";
  return own.join() === "Alt" && key.startsWith("Arrow") ? "taken" : null;
}

const ids = Object.keys(DEFAULTS) as CommandId[];

/** What runs a command now. A choice of the user takes its keys from a default of another command. */
export function combosOf(id: CommandId, os: Os, changes: Changes): string[] {
  const own = changes[id];
  if (own !== undefined) return own ? [own] : [];
  const chosen = Object.values(changes);
  return DEFAULTS[id][os].filter((combo) => !chosen.includes(combo));
}

export const commandFor = (combo: string, os: Os, changes: Changes): CommandId | null =>
  ids.find((id) => combosOf(id, os, changes).includes(combo)) ?? null;

/** Reads what was saved and leaves out what is not a shortcut of this application any more. */
export function readChanges(saved: unknown, os: Os): Changes {
  const found: Changes = {};
  if (typeof saved !== "object" || saved === null) return found;
  for (const id of ids) {
    const combo = (saved as Record<string, unknown>)[id];
    if (typeof combo !== "string" || Object.values(found).includes(combo || "none")) continue;
    if (!combo || !refused(combo, os)) found[id] = combo;
  }
  return found;
}
