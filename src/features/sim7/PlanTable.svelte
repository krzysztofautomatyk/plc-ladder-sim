<script lang="ts">
  /** One list of the plan as a table to write in. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import type { Column, Row } from "./planForm";

  interface Props {
    title: string;
    columns: Column[];
    rows: Row[];
    drives: string[];
    tracks: string[];
    /** Rows with a fault. */
    wrong?: ReadonlySet<number>;
    /** The row whose parts are shown below. */
    chosen?: number;
    onchoose?: (row: number) => void;
    oncell: (row: number, column: Column, value: unknown) => void;
    onadd: () => void;
    onremove: (row: number) => void;
  }
  let { title, columns, rows, drives, tracks, wrong = new Set(), chosen, onchoose, oncell, onadd, onremove }: Props = $props();
  const text = (row: Row, key: string) => String(row[key] ?? "");
</script>

<div class="wrap">
  <table class="tia-table" aria-label={title}>
    <thead><tr>{#each columns as c (c.key)}<th title={c.hint}>{c.label}</th>{/each}<th></th></tr></thead>
    <tbody>
      {#each rows as row, i (i)}
        <tr class:wrong={wrong.has(i)} class:chosen={chosen === i} onfocusin={() => onchoose?.(i)}>
          {#each columns as c (c.key)}
            {@const label = `${c.label}, ${text(row, columns[0]!.key) || i + 1}`}
            <td class:wide={c.kind === "condition"}>
              {#if c.kind === "check"}
                <input type="checkbox" aria-label={label} checked={row[c.key] === true} onchange={(e) => oncell(i, c, e.currentTarget.checked)} />
              {:else if c.kind === "number"}
                <input type="number" step="any" aria-label={label} value={text(row, c.key)} onchange={(e) => oncell(i, c, e.currentTarget.valueAsNumber)} />
              {:else if c.kind === "drive" || c.kind === "track"}
                <select aria-label={label} value={text(row, c.key)} onchange={(e) => oncell(i, c, e.currentTarget.value)}>
                  <option value="">—</option>
                  {#each c.kind === "drive" ? drives : tracks as name (name)}<option>{name}</option>{/each}
                  {#if text(row, c.key) && !(c.kind === "drive" ? drives : tracks).includes(text(row, c.key))}<option>{text(row, c.key)}</option>{/if}
                </select>
              {:else}
                <input type="text" spellcheck="false" aria-label={label} value={text(row, c.key)} onchange={(e) => oncell(i, c, e.currentTarget.value.trim())} />
              {/if}
            </td>
          {/each}
          <td><Button aria-label={t("Usuń {0}", text(row, columns[0]!.key) || i + 1)} title={t("Usuń")} onclick={() => onremove(i)}><Icon name="trash" size={16} /></Button></td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>
<Button onclick={onadd}><Icon name="plus" size={16} /> {t("Dodaj wiersz")}</Button>

<style>
  .wrap {
    overflow-x: auto;
  }
  input[type="number"] {
    width: 92px;
  }
  input[type="text"] {
    width: 100%;
    min-width: 110px;
    font-family: var(--font-mono);
  }
  .wide {
    min-width: 200px;
  }
  .wrong {
    background: var(--red-soft);
  }
  .chosen > td:first-child {
    box-shadow: inset 3px 0 var(--accent);
  }
</style>
