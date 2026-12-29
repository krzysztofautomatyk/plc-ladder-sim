<script lang="ts">
  /** Which signals the drawing shows, and how many of them it has. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { s7 } from "../../sim7/s7.svelte";
  import { editor } from "./editor.svelte";
  import { LAYERS } from "../signals";
  import { signs } from "../drawing/signs.svelte";
</script>

<div class="bar" role="toolbar" aria-label={t("Sygnały na rysunku")}>
  {#each LAYERS() as [layer, label] (layer)}
    <label><input type="checkbox" disabled={editor.editing} checked={!signs.hidden.has(layer)} onchange={(e) => (e.currentTarget.checked ? signs.hidden.delete(layer) : signs.hidden.add(layer))} /> {label}{layer === "safety" ? ` ${signs.safetyPlaced}/${signs.safety.length}` : ""}</label>
  {/each}
  <label title={t("Wymuszone, różne kanały, otwarty obwód safety albo inna wartość niż początkowa")}><input type="checkbox" disabled={!s7.on || editor.editing} bind:checked={signs.onlyUnusual} /> {t("Tylko nietypowe")}</label>
  <span class="count">{t("Na rysunku {0} z {1}{2}", signs.used.length - signs.missing.length, signs.used.length, signs.all.length > signs.used.length ? t(" (rezerwy: {0})", signs.all.length - signs.used.length) : "")}</span>
  {#if signs.missing.length}<button type="button" class="tia-btn" disabled={signs.mapping} title={t("Stawia sygnały przy urządzeniach z ekranów paneli, a resztę obok. Tego, co już ma miejsce, nie rusza.")} onclick={() => void signs.map()}>{signs.mapping ? t("Rozmieszczanie…") : t("Rozmieść automatycznie")}</button>{/if}
  {#if signs.proposed}<span class="offer">{t("Propozycje: {0}", signs.proposed)} <button type="button" class="tia-btn" onclick={() => editor.approve()}>{t("Zatwierdź wszystkie")}</button></span>{/if}
  <span class="gap"></span>
  <button type="button" class="tia-btn" class:active={signs.panel} aria-pressed={signs.panel} disabled={editor.editing} onclick={() => (signs.panel = !signs.panel)}><Icon name="search" size={12} /> {t("Sygnały i strefy")}</button>
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    align-items: center;
    padding: 5px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card-2);
    font-size: 11.5px;
  }
  label {
    display: inline-flex;
    gap: 4px;
    align-items: center;
  }
  .count {
    font-weight: 600;
  }
  .offer {
    color: var(--purple);
  }
  .gap {
    flex: 1;
  }
</style>
