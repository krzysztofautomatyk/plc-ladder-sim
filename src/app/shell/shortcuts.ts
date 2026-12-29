/** Keys that work in the whole window. The keys of the ladder are in `features/ladder/lib/shortcuts.ts`. */
import { ladder } from "../../features/ladder/lib/ladderEditing.svelte";
import { mirror } from "../../features/mirror/mirror.svelte";
import { OF_SCENE, scene } from "../../features/sim7/scene.svelte";
import { isBrowserKey, isMod, OS } from "../../shared/lib/keys";
import { plc } from "../../shared/stores/plc.svelte";
import { askNewProject } from "../../features/projects/newProject.svelte";
import { saveProjectAsNow, saveProjectNow } from "../../features/projects/projectActions";
import { editorHistory } from "./history.svelte";
import { shell } from "./shell.svelte";
import { editorTabs } from "./tabs.svelte";

export function onShortcut(e: KeyboardEvent) {
  if (e.key === "Escape") {
    shell.menu = null;
    return;
  }
  const target = e.target as HTMLElement | null;
  const typing =
    !!target &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.tagName === "SELECT" ||
      target.isContentEditable);
  const mod = isMod(e);
  // The desktop window keeps these from the web view; see isBrowserKey.
  if (import.meta.env.PROD && isBrowserKey(e)) e.preventDefault();
  // On a Mac ⌘Q belongs to the application menu, on Windows Alt+F4 to the system.
  if (OS === "linux" && mod && e.key.toLowerCase() === "q") {
    e.preventDefault();
    shell.menu = null;
    shell.quitOpen = true;
    return;
  }
  if (mod && e.shiftKey && e.key.toLowerCase() === "t") {
    e.preventDefault();
    editorTabs.reopenLast();
    return;
  }
  if (mod && e.key.toLowerCase() === "s") {
    e.preventDefault();
    shell.menu = null;
    if (e.shiftKey) void saveProjectAsNow();
    else void saveProjectNow();
    return;
  }
  if (mod && e.key.toLowerCase() === "f" && !e.shiftKey) {
    if (plc.activeProjectId !== null) {
      e.preventDefault();
      shell.menu = null;
      if (plc.view === "mirror" && mirror.index) mirror.searching = true;
      else shell.usageSearchOpen = true;
    }
    return;
  }
  if (mod && e.shiftKey && e.key.toLowerCase() === "f") {
    if (plc.activeProjectId === null) return;
    e.preventDefault();
    shell.menu = null;
    ladder.openDialog("replace");
    return;
  }
  if (typing) return;
  if (mod && e.key.toLowerCase() === "n") {
    e.preventDefault();
    shell.menu = null;
    askNewProject();
  } else if (mod && e.key.toLowerCase() === "o") {
    e.preventDefault();
    shell.menu = null;
    shell.openProjectFile();
  } else if (mod && e.key.toLowerCase() === "z") {
    e.preventDefault();
    // The pages of the simulation have a history of their own.
    const own = plc.view === "mirror" && OF_SCENE.includes(mirror.active);
    if (e.shiftKey) void (own ? scene.redo() : editorHistory.redo());
    else void (own ? scene.undo() : editorHistory.undo());
  } else if (mod && OS !== "mac" && e.key.toLowerCase() === "y") {
    e.preventDefault();
    if (plc.view === "mirror" && OF_SCENE.includes(mirror.active)) void scene.redo();
    else editorHistory.redo();
  }
}
