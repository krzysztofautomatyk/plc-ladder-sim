/**
 * One stop of Tab for a whole bar: Tab goes to the button that had the focus last, and ← → Home End walk between the
 * buttons. For `use:roving` on an element with `role="toolbar"` or `role="menubar"`.
 */
import { tabTarget } from "../components/tabKeys";

const BUTTONS = "button";

/** A button that takes part. `aria-disabled` ones do: their name and state can still be read. */
const usable = (b: HTMLButtonElement) => !b.disabled && b.offsetParent !== null;

export function roving(bar: HTMLElement) {
  let last: HTMLElement | null = null;

  const all = () => [...bar.querySelectorAll<HTMLButtonElement>(BUTTONS)].filter(usable);

  function settle() {
    const buttons = all();
    const stop = buttons.find((b) => b === last) ?? buttons[0];
    for (const b of bar.querySelectorAll<HTMLButtonElement>(BUTTONS)) {
      const index = b === stop ? 0 : -1;
      if (b.tabIndex !== index) b.tabIndex = index;
    }
  }
  function onFocus(e: FocusEvent) {
    const button = (e.target as HTMLElement).closest<HTMLElement>(BUTTONS);
    if (!button) return;
    last = button;
    settle();
  }
  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
    const buttons = all();
    const at = buttons.indexOf(e.target as HTMLButtonElement);
    const to = at < 0 ? null : tabTarget(e.key, at, buttons.length);
    if (to === null) return;
    e.preventDefault();
    e.stopPropagation();
    buttons[to]!.focus();
  }

  bar.addEventListener("focusin", onFocus);
  bar.addEventListener("keydown", onKey);
  // Buttons come, go and are switched off.
  const watch = new MutationObserver(settle);
  watch.observe(bar, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled"] });
  settle();
  return {
    destroy() {
      watch.disconnect();
      bar.removeEventListener("focusin", onFocus);
      bar.removeEventListener("keydown", onKey);
    },
  };
}
