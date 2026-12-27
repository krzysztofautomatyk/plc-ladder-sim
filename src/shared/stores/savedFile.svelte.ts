/** The notice about the file that was saved last, or could not be saved. */
import type { SavedFile } from "../lib/types";

const SHOWN_MS = 15_000;

class SavedFileNotice {
  file = $state<SavedFile | null>(null);
  error = $state("");
  private timer: ReturnType<typeof setTimeout> | undefined;

  show(file: SavedFile) {
    this.hide();
    this.file = file;
    this.timer = setTimeout(() => this.hide(), SHOWN_MS);
  }

  /** Stays until it is closed: something is missing that the user counts on. */
  fail(name: string, error: string) {
    this.hide();
    this.error = `${name}: ${error}`;
  }

  hide() {
    clearTimeout(this.timer);
    this.file = null;
    this.error = "";
  }
}

export const savedFile = new SavedFileNotice();
