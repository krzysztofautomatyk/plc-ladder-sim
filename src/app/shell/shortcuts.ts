/**
 * Keys that work in the whole window. Which key runs what is in `shared/lib/keymap.ts` and can be changed by the user.
 * The keys of the ladder are in `features/ladder/lib/shortcuts.ts`.
 */
import type { CommandId } from "../../shared/lib/keymap";
import { isBrowserKey, isMod, isTyping, OS } from "../../shared/lib/keys";
import { keymap } from "../../shared/stores/keymap.svelte";
import { command } from "./commands";
import { shell } from "./shell.svelte";

/** In a text field these belong to the text. */
const OF_TEXT: CommandId[] = ["undo", "redo"];

/** First of all, also in a dialog: the desktop window keeps these from the web view; see isBrowserKey. */
export function keepFromBrowser(e: KeyboardEvent) {
  if (import.meta.env.PROD && isBrowserKey(e)) e.preventDefault();
}

export function onShortcut(e: KeyboardEvent) {
  if (e.key === "Escape") {
    shell.menu = null;
    return;
  }
  // On a Mac ⌘Q belongs to the application menu, on Windows Alt+F4 to the system.
  if (OS === "linux" && isMod(e) && e.key.toLowerCase() === "q") {
    e.preventDefault();
    shell.menu = null;
    shell.quitOpen = true;
    return;
  }
  const id = keymap.pressed(e);
  if (!id) return;
  const typing = isTyping(e.target);
  if (typing && OF_TEXT.includes(id)) return;
  e.preventDefault();
  // A key that is held down must not start and stop the PLC again and again.
  if (e.repeat && !OF_TEXT.includes(id)) return;
  // As a click on the icon does it: the value that is being typed counts.
  if (typing) (e.target as HTMLElement).blur();
  const { disabled, run } = command(id);
  if (disabled) return;
  shell.menu = null;
  void run();
}
