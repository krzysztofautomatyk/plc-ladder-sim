/**
 * Registry of the sources that can hold unsaved edits, and the one question
 * asked before an action throws them away. Each source registers itself, so the
 * store can protect the draft of a view without importing that view.
 */
const IDS = ["program", "watchTables", "tags", "modbusMap", "allocation", "blocks"] as const;
export type UnsavedId = (typeof IDS)[number];

export interface UnsavedSource {
  label: string;
  isDirty: () => boolean;
  /** Takes the current value after an action has replaced it. */
  reload?: () => void;
  /** Puts the edits into the project; false when that failed. */
  save?: () => Promise<boolean>;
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

  /** Labels of every source that holds unsaved edits, in one order for any import order. */
  get dirtyLabels(): string[] {
    return this.labelsOf([...IDS]);
  }

  /** Every source is asked, so that a reader depends on all of them. */
  private labelsOf(ids: UnsavedId[]): string[] {
    return ids
      .map((id) => this.sources.get(id))
      .filter((source) => source?.isDirty())
      .map((source) => source!.label);
  }

  get anyDirty(): boolean {
    return this.dirtyLabels.length > 0;
  }

  /**
   * `true` at once when none of `ids` (default: all) is dirty, otherwise the
   * user's answer. A second question while one is open gets `false`.
   */
  confirmDiscard(ids?: UnsavedId[]): Promise<boolean> {
    const labels = ids ? this.labelsOf(ids) : this.dirtyLabels;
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

  isDirty(id: UnsavedId): boolean {
    return this.sources.get(id)?.isDirty() ?? false;
  }

  /** For „Save project”: a source without a way of its own is saved elsewhere. */
  async save(id: UnsavedId): Promise<boolean> {
    return (await this.sources.get(id)?.save?.()) ?? true;
  }

  reload(id: UnsavedId) {
    this.sources.get(id)?.reload?.();
  }
}

export const unsaved = new Unsaved();
