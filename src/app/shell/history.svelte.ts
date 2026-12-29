/** Undo and redo of the editor: whole snapshots of programs and Watch tables. */
import { untrack } from "svelte";
import { t } from "../../shared/i18n/index.svelte";
import { plc } from "../../shared/stores/plc.svelte";

const DEPTH = 50;

class EditorHistory {
  private past = $state.raw<string[]>([]);
  private future = $state.raw<string[]>([]);
  private last = "";

  readonly canUndo = $derived(this.past.length > 0);
  readonly canRedo = $derived(this.future.length > 0);

  /** Follows the editor. Called once while the shell is being created. */
  follow() {
    $effect(() => {
      void plc.historyEpoch;
      untrack(() => this.reset());
    });
    // Reading the snapshot tracks every edit, so nothing has to be sampled by a timer.
    // The end of a longer action runs it again and records what that action left.
    $effect(() => {
      if (plc.busy || plc.applying) return;
      const now = plc.editorSnapshot();
      untrack(() => this.record(now));
    });
  }

  reset() {
    this.past = [];
    this.future = [];
    this.last = plc.editorSnapshot();
  }

  record(now: string) {
    if (now === this.last) return;
    const previous = this.last;
    this.last = now;
    if (!previous) return;
    this.past = [...this.past.slice(1 - DEPTH), previous];
    this.future = [];
  }

  undo() {
    if (!plc.busy && !plc.applying) this.record(plc.editorSnapshot());
    const previous = this.past.at(-1);
    if (!previous) return;
    const current = plc.editorSnapshot();
    if (!plc.restoreEditorSnapshot(previous)) return;
    this.future = [...this.future, current];
    this.past = this.past.slice(0, -1);
    // The restored state can normalize the JSON; store what is shown now.
    this.last = plc.editorSnapshot();
    plc.message = t("Undo");
  }

  redo() {
    const next = this.future.at(-1);
    if (!next) return;
    const current = plc.editorSnapshot();
    if (!plc.restoreEditorSnapshot(next)) return;
    this.past = [...this.past, current];
    this.future = this.future.slice(0, -1);
    this.last = plc.editorSnapshot();
    plc.message = t("Redo");
  }
}

export const editorHistory = new EditorHistory();
