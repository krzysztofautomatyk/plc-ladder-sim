/**
 * Registry of the sources that can hold unsaved edits, and the one question
 * asked before an action throws them away. Each source registers itself, so the
 * store can protect the draft of a view without importing that view.
 */
export type UnsavedId = "program" | "tags" | "modbusMap" | "allocation";

export interface UnsavedSource {
  label: string;
  isDirty: () => boolean;
  /** Takes the current value after an action has replaced it. */
  reload?: () => void;
}

class Unsaved {
  /** Labels of the open question, `null` while none is open. */
  question = $state<string[] | null>(null);
  /** A plain map: every source registers when its module is imported. */
  private sources = new Map<UnsavedId, UnsavedSource>();
  private resolve: ((discard: boolean) => void) | null = null;

  register(id: UnsavedId, source: UnsavedSource) {
    this.sources.set(id, source);
  }

  /** Every source is asked, so that a reader depends on all of them. */
  private dirtyLabels(ids: UnsavedId[] = [...this.sources.keys()]): string[] {
    return ids
      .map((id) => this.sources.get(id))
      .filter((source) => source?.isDirty())
      .map((source) => source!.label);
  }

  get anyDirty(): boolean {
    return this.dirtyLabels().length > 0;
  }

  /**
   * `true` at once when none of `ids` (default: all) is dirty, otherwise the
   * user's answer. A second question while one is open gets `false`.
   */
  confirmDiscard(ids?: UnsavedId[]): Promise<boolean> {
    const labels = this.dirtyLabels(ids);
    if (labels.length === 0) return Promise.resolve(true);
    if (this.resolve) return Promise.resolve(false);
    this.question = labels;
    return new Promise((resolve) => {
      this.resolve = resolve;
    });
  }

  answer(discard: boolean) {
    const resolve = this.resolve;
    if (!resolve) return;
    this.resolve = null;
    this.question = null;
    resolve(discard);
  }

  reload(id: UnsavedId) {
    this.sources.get(id)?.reload?.();
  }
}

export const unsaved = new Unsaved();
