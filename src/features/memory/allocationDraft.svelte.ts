/**
 * Unsaved counts of the Memory allocation view. They live outside the
 * component, so that they are still there after a visit to another view. Same
 * rules as the Modbus draft: a sync replaces the counts only when the backend
 * content differs from the one seen last.
 */
import { t } from "../../shared/i18n/index.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { unsaved } from "../../shared/stores/unsaved.svelte";
import type { MemoryConfig } from "../../shared/types";

/** The fields as the form holds them: an emptied number input gives `null`. */
export type AllocationValues = { [K in keyof MemoryConfig]: number | null };

export const DEFAULT_ALLOCATION: MemoryConfig = {
  inputs: 128,
  outputs: 128,
  markers: 1024,
  data16: 1024,
  data32: 0,
  internal16: 1024,
  timers: 64,
  counters: 64,
};

const FIELDS = Object.keys(DEFAULT_ALLOCATION) as (keyof MemoryConfig)[];

/** The values in a fixed order, so that the key order of the backend does not matter. */
const content = (values: AllocationValues) => JSON.stringify(FIELDS.map((k) => values[k]));

export class AllocationDraft {
  values = $state<AllocationValues>({ ...DEFAULT_ALLOCATION });

  private seen: string | null = null;

  // No sync or load method may read a $state field: the calling effect would depend on the draft and undo edits.
  sync(config: MemoryConfig) {
    if (content(config) !== this.seen) this.load(config);
  }

  load(config: MemoryConfig) {
    this.seen = content(config);
    this.values = { ...config };
  }

  /** True when the form differs from the configuration loaded last. */
  isDirty(): boolean {
    // The values are read first: an early return on `seen` would cut the dependency on them.
    const current = content(this.values);
    return this.seen !== null && current !== this.seen;
  }

  /**
   * Saves the fields; after a refusal they stay as the user left them. The view
   * does not call this while a field is empty.
   */
  async save(): Promise<string | null> {
    const error = await plc.saveMemoryConfig({ ...this.values } as MemoryConfig);
    // Load here too: the backend may answer with the content seen last.
    if (error === null) this.load(plc.memoryConfig);
    return error;
  }
}

/** The draft of the view; one for the whole session of the app. */
export const allocationDraft = new AllocationDraft();

unsaved.register("allocation", {
  get label() { return t("Przydział pamięci (niezapisany)"); },
  isDirty: () => allocationDraft.isDirty(),
  reload: () => allocationDraft.load(plc.memoryConfig),
});
