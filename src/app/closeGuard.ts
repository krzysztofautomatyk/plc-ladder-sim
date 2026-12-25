/**
 * The window and the page with unsaved edits: what is reported to Rust, what
 * happens on a close request and which clicks keep the context menu.
 */
import { api } from "../shared/lib/api";

export async function reportUnsaved(dirty: boolean): Promise<void> {
  await api.setUnsavedChanges(dirty);
}

export async function onCloseRequested(): Promise<void> {
  await api.discardAndClose();
}

export function onBeforeUnload(_e: BeforeUnloadEvent): void {}

export function isOnSelection(_selection: Selection | null, _x: number, _y: number): boolean {
  return true;
}

export function keepsContextMenu(_target: EventTarget | null, _onSelection: boolean): boolean {
  return true;
}

export function onContextMenu(_e: MouseEvent): void {}
