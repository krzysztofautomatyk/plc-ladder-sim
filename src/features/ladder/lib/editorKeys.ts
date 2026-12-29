/** Keys and clipboard of the ladder editor. */
import { plc } from "../../../shared/stores/plc.svelte";
import { fieldsOf } from "../../../shared/ladder/elementFields";
import { isMod, isTyping } from "../../../shared/lib/keys";
import { nextCell, type ArrowDir } from "./cellNav";
import { ladder } from "./ladderEditing.svelte";
import { kindForKey } from "./shortcuts";

const ARROWS: Record<string, ArrowDir> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "up",
  ArrowDown: "down",
};
const COMMANDS: Record<string, () => void> = {
  c: () => ladder.copy(),
  x: () => ladder.cut(),
  v: () => ladder.paste(),
  d: () => ladder.duplicate(),
  a: () => ladder.selectAll(),
};

const simulating = () => ladder.readOnly;

/** Keys belong to the diagram unless another part of the window has the focus. */
function keysAreOurs(target: EventTarget | null): boolean {
  if (plc.view !== "ladder" || isTyping(target)) return false;
  if (document.querySelector('[aria-modal="true"], [role="menu"]')) return false;
  return !(target as HTMLElement | null)?.closest?.(".nav-panel, .watch-dock, .watch-floating");
}

const cells = () =>
  [...document.querySelectorAll<HTMLElement>(".editor-canvas [data-element-id]")];

function goTo(dir: ArrowDir) {
  const all = cells();
  const inNetwork = (c: HTMLElement) =>
    c.closest<HTMLElement>("[data-rung-id]")?.dataset.rungId === plc.selectedRungId;
  const from = ladder.selection.at(-1);
  const id = from
    ? nextCell(
        all.map((c) => {
          const { left, top, right, bottom } = c.getBoundingClientRect();
          return { id: c.dataset.elementId!, left, top, right, bottom };
        }),
        from,
        dir,
      )
    : (all.find(inNetwork) ?? all[0])?.dataset.elementId;
  if (!id) return;
  ladder.select(id);
  const cell = all.find((c) => c.dataset.elementId === id)!;
  cell.focus({ preventScroll: true });
  cell.scrollIntoView({ block: "nearest", inline: "nearest" });
}

/** Time of the last clipboard key, to know a DOM event that repeats it. */
let clipKeyAt = 0;

function onKey(e: KeyboardEvent) {
  if (e.defaultPrevented || !keysAreOurs(e.target)) return;
  const letter = e.key.toLowerCase();
  if (e.metaKey || e.ctrlKey) {
    // Win/Super, Control on a Mac and AltGr are not the command modifier.
    if (!isMod(e)) return;
    if (e.shiftKey && !e.altKey && letter === "d") {
      e.preventDefault();
      ladder.openDialog("copies");
      return;
    }
    const command = COMMANDS[letter];
    if (!command || e.altKey || e.shiftKey) return;
    if (simulating() && letter !== "c" && letter !== "a") return;
    // Marked text, e.g. of a message, is copied as text.
    if (letter === "c" && window.getSelection()?.toString()) return;
    e.preventDefault();
    clipKeyAt = e.timeStamp;
    command();
    return;
  }
  if (e.key === "Escape") {
    if (ladder.why) ladder.closeWhy();
    else ladder.clear();
    return;
  }
  const dir = ARROWS[e.key];
  if (dir) {
    e.preventDefault();
    if (e.altKey) ladder.move(dir);
    else goTo(dir);
    return;
  }
  if ((letter === "a" && !e.altKey) || e.key === "?") {
    e.preventDefault();
    // In the simulation a click forces a value, so the element with the focus counts.
    const cell = (e.target as HTMLElement).closest<HTMLElement>("[data-element-id]");
    if (simulating() && cell) ladder.select(cell.dataset.elementId!);
    if (letter === "a") ladder.addToWatch();
    else ladder.askWhy();
    return;
  }
  if (simulating() || e.altKey) return;
  const one = ladder.selection.length === 1 ? ladder.element(ladder.selection[0]!) : null;
  if (e.key === "Delete" || e.key === "Backspace") {
    e.preventDefault();
    ladder.remove();
  } else if (e.key === "F2" && one) {
    e.preventDefault();
    const field = fieldsOf(one.type)[0];
    if (field) ladder.startInline(one.id, field.key);
  } else if (e.key === "Enter" && one && e.target === document.body) {
    e.preventDefault();
    ladder.openProperties(one.id);
  } else if (letter === "n") {
    e.preventDefault();
    ladder.addNetwork("below");
  } else if (letter === "g") {
    e.preventDefault();
    ladder.openDialog("templates");
  } else {
    const kind = kindForKey(e.key);
    if (!kind) return;
    e.preventDefault();
    ladder.insert(kind);
  }
}

/** The Edit menu of the desktop window sends these without a key press. */
function onClipboard(e: ClipboardEvent, command: () => void) {
  if (e.timeStamp - clipKeyAt < 300 || !keysAreOurs(e.target)) return;
  if (window.getSelection()?.toString()) return;
  if (simulating() && e.type !== "copy") return;
  e.preventDefault();
  command();
}

/** Text is marked with the mouse; without it, it is Select All of the Edit menu. */
let mouseDown = false;
function onSelectStart(e: Event) {
  if (mouseDown || !keysAreOurs(document.activeElement)) return;
  e.preventDefault();
  ladder.selectAll();
}

/** For `<svelte:window>` and `<svelte:document>` of the editor. */
export const editorKeys = {
  onKey,
  onCopy: (e: ClipboardEvent) => onClipboard(e, COMMANDS.c!),
  onCut: (e: ClipboardEvent) => onClipboard(e, COMMANDS.x!),
  onPaste: (e: ClipboardEvent) => onClipboard(e, COMMANDS.v!),
  onMouse: (down: boolean) => (mouseDown = down),
  onSelectStart,
};
