/**
 * Svelte action: keeps a text box free of values its rule refuses, whether they
 * are typed, pasted, dropped or composed. Deleting and undo always work, so
 * nobody gets stuck in a field.
 */
import type { TypingRule } from "./typingRules";

export interface OnlyAllowed extends TypingRule {
  /** Gets the text that was refused, to say why. */
  refused?: (text: string) => void;
}

const FLASH_MS = 350;

export function onlyAllowed(node: HTMLInputElement, options: OnlyAllowed) {
  let rule = options;
  let last = node.value;
  let flash: ReturnType<typeof setTimeout> | undefined;

  function refuse(text: string) {
    node.dataset.refused = "";
    clearTimeout(flash);
    flash = setTimeout(() => delete node.dataset.refused, FLASH_MS);
    rule.refused?.(text);
  }

  /** What the box would hold after `part` goes in at the caret. */
  function preview(part: string) {
    const value = node.value;
    let start = node.selectionStart ?? value.length;
    const end = node.selectionEnd ?? start;
    if (start === value.length && /^\d/.test(part) && rule.zero?.test(value)) {
      start = value.replace(/0+$/, "").length;
    }
    const head = value.slice(0, start) + part;
    return { text: head + value.slice(end), head, start, end };
  }

  /** Puts text in by hand and tells the page about it, as the browser would. */
  function put(part: string, start: number, end: number) {
    node.setRangeText(part, start, end, "end");
    node.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertText", data: part }));
  }

  /** True when the browser may put `raw` in itself. */
  function check(raw: string, part: string): boolean {
    const next = preview(part);
    if (!rule.accepts(next.text, next.head)) {
      refuse(next.text);
      return false;
    }
    if (part === raw && next.start === (node.selectionStart ?? next.start)) return true;
    put(part, next.start, next.end);
    return false;
  }

  function onBeforeInput(e: InputEvent) {
    last = node.value;
    // Paste has its own event; for a drop the caret is not in its place yet.
    if (e.data == null || e.isComposing || /^(delete|history|insertFromPaste|insertFromDrop)/.test(e.inputType)) return;
    if (!check(e.data, rule.clean?.(e.data) ?? e.data)) e.preventDefault();
  }

  function onPaste(e: ClipboardEvent) {
    const raw = e.clipboardData?.getData("text/plain") ?? "";
    last = node.value;
    // A cell copied from a sheet brings a tab or a line end along.
    const text = raw.replace(/\s+/g, " ").trim();
    if (!check(raw, rule.clean?.(text) ?? text)) e.preventDefault();
  }

  /** Whatever came in past the checks above. True when it was taken back. */
  function takeBack(): boolean {
    const text = node.value;
    if (rule.accepts(text, text.slice(0, node.selectionStart ?? text.length))) return false;
    node.value = last;
    refuse(text);
    return true;
  }

  function onInput(e: Event) {
    const { inputType = "", isComposing = false } = e as InputEvent;
    if (isComposing) return;
    if (!/^(delete|history)/.test(inputType) && takeBack()) e.stopImmediatePropagation();
    else last = node.value;
  }

  function onCompositionEnd() {
    if (takeBack()) node.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "historyUndo" }));
  }

  const remember = () => (last = node.value);

  node.addEventListener("focus", remember);
  node.addEventListener("beforeinput", onBeforeInput);
  node.addEventListener("paste", onPaste);
  // First in line: nobody else may see a text that is taken back.
  node.addEventListener("input", onInput, { capture: true });
  node.addEventListener("compositionstart", remember);
  node.addEventListener("compositionend", onCompositionEnd);

  return {
    update(next: OnlyAllowed) {
      rule = next;
    },
    destroy() {
      clearTimeout(flash);
      node.removeEventListener("focus", remember);
      node.removeEventListener("beforeinput", onBeforeInput);
      node.removeEventListener("paste", onPaste);
      node.removeEventListener("input", onInput, { capture: true });
      node.removeEventListener("compositionstart", remember);
      node.removeEventListener("compositionend", onCompositionEnd);
    },
  };
}
