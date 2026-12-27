/**
 * Questions asked from anywhere, in place of `window.confirm` and
 * `window.prompt`, which the desktop window does not always show.
 */
import type { ConfirmRequest } from "../components/ConfirmDialog.svelte";
import type { PromptRequest } from "../components/PromptDialog.svelte";

type Question =
  | { kind: "confirm"; ask: ConfirmRequest; answer: (yes: boolean) => void }
  | { kind: "prompt"; ask: PromptRequest; answer: (text: string | null) => void };

class Dialogs {
  current = $state.raw<Question | null>(null);

  /** True only when the person agreed. */
  confirm(ask: ConfirmRequest): Promise<boolean> {
    return new Promise((resolve) => this.show({ kind: "confirm", ask, answer: resolve }));
  }

  /** The text, or null when the person gave up. */
  prompt(ask: PromptRequest): Promise<string | null> {
    return new Promise((resolve) => this.show({ kind: "prompt", ask, answer: resolve }));
  }

  /** Nobody may be left waiting: a new question answers the old one with no. */
  private show(next: Question) {
    this.cancel();
    this.current = next;
  }

  cancel() {
    const old = this.current;
    this.current = null;
    if (old?.kind === "confirm") old.answer(false);
    else old?.answer(null);
  }

  reply(value: boolean | string | null) {
    const q = this.current;
    this.current = null;
    if (q?.kind === "confirm") q.answer(value === true);
    else q?.answer(typeof value === "string" ? value : null);
  }
}

export const dialogs = new Dialogs();
