<script lang="ts">
  /** The arrows beside the lines that can be folded. By key it goes with Ctrl+Shift+[ and ]. */
  import { t } from "../../../shared/i18n/index.svelte";

  interface Mark {
    /** Line as it is seen, from 0, and its number in the whole text. */
    line: number;
    number: number;
    folded: boolean;
  }
  let { marks, row, toggle }: { marks: Mark[]; row: number; toggle: (line: number) => void } = $props();
</script>

<div class="marks">
  {#each marks as m (m.line)}
    <button
      type="button"
      tabindex="-1"
      aria-expanded={!m.folded}
      aria-label={m.folded ? t("Rozwiń od wiersza {0}", m.number) : t("Zwiń od wiersza {0}", m.number)}
      style:top="{m.line * row}px"
      onpointerdown={(e) => e.preventDefault()}
      onclick={() => toggle(m.line)}>{m.folded ? "▸" : "▾"}</button
    >
  {/each}
</div>

<style>
  .marks {
    position: relative;
    flex: none;
    width: 18px;
  }
  button {
    position: absolute;
    left: 0;
    width: 18px;
    height: 21px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-muted);
    font: inherit;
    line-height: 21px;
    cursor: pointer;
  }
  button:hover,
  [aria-expanded="false"] {
    color: var(--accent-text);
  }
</style>
