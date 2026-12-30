<script lang="ts">
  /** The colours of one watch table. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { WatchColor, WatchTable } from "../../shared/types";

  let { table, colors }: { table: WatchTable; colors: WatchColor[] } = $props();
</script>

<details class="wf-palette">
<summary>
  {t("Kolory tabeli ({0}) — osobna paleta tej tabeli (tło + kolor czcionki)", colors.length)}
</summary>
<div class="wf-palette-grid">
  {#each colors as color (color.id)}
    <div
      class="wf-color-card"
      style="background:{color.background};color:{color.foreground}"
    >
      <div class="wf-color-top">
        <input
          class="wf-color-name"
          value={color.name}
          title={t("Nazwa koloru")}
          aria-label={t("Nazwa koloru")}
          oninput={(e) =>
            plc.setWatchColor(table.id, color.id, { name: e.currentTarget.value })}
        />
        {#if colors.length > 1}
          <button
            type="button"
            class="wf-color-del"
            title={t("Usuń kolor z palety")}
            aria-label={t("Usuń kolor {0} z palety", color.name)}
            onclick={() => plc.removeWatchColor(table.id, color.id)}>×</button
          >
        {/if}
      </div>
      <span class="wf-color-sample">{t("Awaria 1")}</span>
      <div class="wf-color-pickers">
        <label title={t("Kolor tła")}>
          <span>{t("Tło")}</span>
          <input
            type="color"
            value={color.background}
            aria-label={t("Tło: {0}", color.name)}
            oninput={(e) =>
              plc.setWatchColor(table.id, color.id, { background: e.currentTarget.value })}
          />
        </label>
        <label title={t("Kolor czcionki")}>
          <span>{t("Tekst")}</span>
          <input
            type="color"
            value={color.foreground}
            aria-label={t("Kolor czcionki: {0}", color.name)}
            oninput={(e) =>
              plc.setWatchColor(table.id, color.id, { foreground: e.currentTarget.value })}
          />
        </label>
      </div>
    </div>
  {/each}
  <Button
    class="wf-color-add"
    onclick={() => plc.addWatchColor(table.id)}>{t("+ Dodaj kolor")}</Button
  >
</div>
</details>

<style>
  .wf-palette {
    margin: 8px 12px 0;
    border: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    flex-shrink: 0;
    font-size: 14px;
  }
  .wf-palette > summary {
    cursor: pointer;
    padding: 6px 10px;
    font-weight: 600;
    color: var(--tia-blue-dark);
    user-select: none;
  }
  .wf-palette-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px 10px;
    max-height: 210px;
    overflow: auto;
  }
  .wf-color-card {
    width: 180px;
    border: 1px solid var(--border-strong);
    padding: 5px 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    box-shadow: var(--shadow-md);
  }
  .wf-color-top {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .wf-color-name {
    flex: 1;
    min-width: 0;
    font-size: 14px;
    font-weight: 600;
    border-color: transparent;
    background: var(--bg-card);
    color: var(--text);
    padding: 2px 4px;
  }
  .wf-color-del {
    border: none;
    background: var(--border);
    color: inherit;
    width: 24px;
    height: 24px;
    line-height: 1;
    font-weight: 600;
    padding: 0;
    flex-shrink: 0;
  }
  .wf-color-del:hover {
    background: var(--bg-overlay);
  }
  .wf-color-sample {
    font-weight: 600;
    font-size: 14px;
    padding: 2px 4px;
    background: var(--bg-card-2);
  }
  .wf-color-pickers {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .wf-color-pickers label {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 12px;
    font-weight: 600;
  }
  .wf-color-pickers input[type="color"] {
    width: 26px;
    height: 24px;
    border: 1px solid var(--border-strong);
    padding: 1px;
    background: var(--bg-card);
    cursor: pointer;
  }
  .wf-palette-grid :global(.wf-color-add) {
    align-self: center;
  }
</style>
