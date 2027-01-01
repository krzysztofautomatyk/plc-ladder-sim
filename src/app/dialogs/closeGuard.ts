/**
 * The window and the page with unsaved edits: what is reported to Rust, what
 * happens on a close request and which clicks keep the context menu.
 *
 * Rust closes a window that stays silent for 5 s after a close request, so every
 * request is answered with a report and no report is waited for longer than 1 s.
 */
import { recovery } from "../../features/step7/session/recovery.svelte";
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import { plc } from "../../shared/stores/plc.svelte";
import { unsaved } from "../../shared/stores/unsaved.svelte";

const REPORT_TIMEOUT_MS = 1000;
/** Input types with text to copy or paste. */
const TEXT_INPUTS = ["text", "search", "number", "password", "email", "tel", "url"];

/** The value to send next; a newer one replaces it. */
let waiting: boolean | null = null;
let sending: Promise<void> | null = null;
/** The user chose Discard changes, so the window may go. */
let discarding = false;

const errorDetail = (error: string | null | undefined) => (error ? ` (${error})` : "");

/** One report on the way at a time, so an older value never overtakes a newer one. */
export function reportUnsaved(dirty: boolean): Promise<void> {
  waiting = dirty;
  sending ??= sendWaiting();
  return sending;
}

async function sendWaiting() {
  while (waiting !== null) {
    const value = waiting;
    waiting = null;
    await send(value);
  }
  sending = null;
}

async function send(value: boolean) {
  const reply = api.setUnsavedChanges(value);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<null>((resolve) => {
    timer = setTimeout(() => resolve(null), REPORT_TIMEOUT_MS);
  });
  const result = await Promise.race([reply, timeout]);
  clearTimeout(timer);
  if (result?.ok) return;

  const error = result ? result.error : t("no reply in 1 s");
  plc.problem = t("Unsaved changes not reported, the window may close without asking.{0}", errorDetail(error));
  // A late reply may have put an old value back in Rust.
  if (!result) void reply.then(() => reportUnsaved(unsaved.anyDirty));
}

export async function onCloseRequested(): Promise<void> {
  if (discarding) return discardAndClose();
  // Not awaited: the question must not depend on the backend. The report is
  // what tells Rust that this window is alive.
  void reportUnsaved(unsaved.anyDirty);
  // `false` also while a question is open: the report was all there was to do.
  if (!(await unsaved.confirmDiscard())) return;
  discarding = true;
  await discardAndClose();
}

/**
 * File → Zakończ after the user confirmed the question: close without asking
 * about unsaved edits again. A failed close returns to the normal guard.
 */
export async function quitApplication(): Promise<void> {
  discarding = true;
  await discardAndClose();
}

async function discardAndClose() {
  // What the user lets go must not be offered again. The window does not wait for the disk for long.
  await Promise.race([recovery.abandon(), new Promise((r) => setTimeout(r, REPORT_TIMEOUT_MS))]);
  const res = await api.discardAndClose();
  if (res.ok) return;
  discarding = false;
  void reportUnsaved(unsaved.anyDirty);
  plc.problem = t("Window not closed. Close it again.{0}", errorDetail(res.error));
}

/** Guards a page reload (WebView2 and the browser; WKWebView ignores it). */
export function onBeforeUnload(e: BeforeUnloadEvent): void {
  if (!discarding && unsaved.anyDirty) e.preventDefault();
}

/** Whether the point lies on the selected text, not merely that some exists. */
export function isOnSelection(selection: Selection | null, x: number, y: number): boolean {
  if (!selection || selection.isCollapsed) return false;
  for (let i = 0; i < selection.rangeCount; i++) {
    for (const r of Array.from(selection.getRangeAt(i).getClientRects())) {
      if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return true;
    }
  }
  return false;
}

/**
 * The context menu of WKWebView has Reload, which drops the whole program. It
 * stays only where it has Copy or Paste instead: in text fields and on the
 * selection.
 */
export function keepsContextMenu(target: EventTarget | null, onSelection: boolean): boolean {
  if (onSelection) return true;
  const el = target as Partial<HTMLInputElement> | null;
  if (!el) return false;
  if (el.isContentEditable || el.tagName === "TEXTAREA") return true;
  return el.tagName === "INPUT" && TEXT_INPUTS.includes(el.type ?? "");
}

export function onContextMenu(e: MouseEvent): void {
  const onSelection = isOnSelection(window.getSelection(), e.clientX, e.clientY);
  if (!keepsContextMenu(e.target, onSelection)) e.preventDefault();
}
