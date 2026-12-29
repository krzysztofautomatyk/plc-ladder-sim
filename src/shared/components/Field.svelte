<script lang="ts">
  /**
   * A field of a form: its name, the control and one line below, which is the error or else the hint.
   * The control takes `id` and `describedby` from the snippet, so that its name and the line are read with it.
   */
  import type { Snippet } from "svelte";

  interface Props {
    /** For a view that puts the focus here itself. */
    id?: string;
    label: string;
    hint?: string;
    error?: string;
    /** The name beside the control instead of above it. */
    beside?: boolean;
    children: Snippet<[id: string, describedby: string]>;
  }
  const uid = $props.id();
  let { id = uid, label, hint = "", error = "", beside = false, children }: Props = $props();
</script>

<div class="field" class:beside>
  <label for={id}>{label}</label>
  <div class="control">
    {@render children(id, `${id}-note`)}
    <small id="{id}-note" class:error={!!error} aria-live="polite">{error || hint}</small>
  </div>
</div>

<style>
  .field {
    display: grid;
    gap: 4px;
  }
  .beside {
    grid-template-columns: 116px minmax(0, 1fr);
    gap: 12px;
  }
  label {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-strong);
  }
  .beside label {
    padding-top: 7px;
  }
  .control > :global(:is(input, select, textarea)) {
    box-sizing: border-box;
    width: 100%;
    min-height: 32px;
    font-size: 14px;
  }
  .control > :global([aria-invalid="true"]) {
    outline: 2px solid var(--red);
    outline-offset: -2px;
  }
  small {
    display: block;
    margin-top: 4px;
    font-size: 12px;
    color: var(--text-muted);
  }
  small:empty {
    display: none;
  }
  .error {
    color: var(--red-text);
  }
</style>
