<script lang="ts" generics="Id extends string">
  /** Line tabs of Carbon: arrows, Home and End go from one to the next. */
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import { onTabKey } from "./tabKeys";

  interface Props {
    tabs: { id: Id; label: string; icon?: IconName }[];
    value: Id | undefined;
    /** What the row is for, for a screen reader. */
    label: string;
    onselect: (id: Id) => void;
    /** Takes the focus when a dialog opens. */
    autofocus?: boolean;
    /** Buttons behind the tabs. */
    children?: Snippet;
  }
  let { tabs, value, label, onselect, autofocus = false, children }: Props = $props();
  const open = $derived(Math.max(0, tabs.findIndex((one) => one.id === value)));
</script>

<div class="row">
  <div class="tabs" role="tablist" tabindex="-1" aria-label={label} onkeydown={(e) => onTabKey(e, (i) => onselect(tabs[i]!.id))}>
    {#each tabs as tab, i (tab.id)}
      <button
        type="button"
        role="tab"
        aria-selected={tab.id === value}
        tabindex={i === open ? 0 : -1}
        data-autofocus={autofocus && i === open ? "" : undefined}
        onclick={() => onselect(tab.id)}
      >
        {#if tab.icon}<Icon name={tab.icon} size={16} />{/if}{tab.label}
      </button>
    {/each}
  </div>
  {@render children?.()}
</div>

<style>
  .row,
  .tabs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
  }
  .row {
    gap: 4px;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 12px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--text-muted);
    font-size: 14px;
  }
  button:hover {
    border-bottom-color: var(--border-strong);
    color: var(--text-strong);
  }
  button[aria-selected="true"] {
    border-bottom-color: var(--cds-border-interactive);
    color: var(--text-strong);
    font-weight: 600;
  }
</style>
