<script lang="ts">
  /** One program on both sides. Networks that are the same are folded between the ones that differ. */
  import { SvelteSet } from "svelte/reactivity";
  import Icon from "../../../shared/components/Icon.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import type { PlcSymbol } from "../../../shared/types";
  import NetworkRow from "./NetworkRow.svelte";
  import type { ProgramDiff, Row } from "./projects";

  interface Props {
    program: ProgramDiff;
    everything: boolean;
    tagsBefore: PlcSymbol[];
    tagsAfter: PlcSymbol[];
  }
  let { program, everything, tagsBefore, tagsAfter }: Props = $props();

  /** Folds that were opened, by the key of their first network. */
  const opened = new SvelteSet<string>();

  type Part = { fold: false; row: Row } | { fold: true; key: string; rows: Row[] };
  const parts = $derived.by(() => {
    const all: Part[] = [];
    for (const row of program.rows) {
      const last = all.at(-1);
      if (row.kind !== "same") all.push({ fold: false, row });
      else if (last?.fold) last.rows.push(row);
      else all.push({ fold: true, key: row.key, rows: [row] });
    }
    return all;
  });
</script>

{#snippet line(row: Row)}
  <NetworkRow {row} before={program.before} after={program.after} {tagsBefore} {tagsAfter} />
{/snippet}

{#if program.notes.length}
  <ul class="notes">
    {#each program.notes as note, i (i)}<li>{note}</li>{/each}
  </ul>
{/if}
<div class="rows">
  {#each parts as part (part.fold ? `fold${part.key}` : part.row.key)}
    {#if !part.fold}
      {@render line(part.row)}
    {:else if everything || opened.has(part.key)}
      {#each part.rows as row (row.key)}{@render line(row)}{/each}
    {:else}
      <button type="button" class="fold" onclick={() => opened.add(part.key)}>
        <Icon name="chevron-right" size={12} /> {t("Pokaż sieci bez zmian: {0}", part.rows.length)}
      </button>
    {/if}
  {:else}
    <p>{t("Program nie ma żadnej sieci.")}</p>
  {/each}
</div>

<style>
  .rows {
    display: grid;
    gap: 8px;
  }
  .notes {
    margin: 0 0 8px;
    padding: 8px 12px 8px 28px;
    border-left: 4px solid var(--amber);
    background: var(--bg-card);
    font-size: 13px;
    line-height: 1.6;
    user-select: text;
  }
  .fold {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 32px;
    border: 1px dashed var(--border);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .fold:hover {
    background: var(--bg-hover);
    color: var(--text);
  }
  p {
    margin: 0;
    padding: 12px;
    color: var(--text-muted);
  }
</style>
