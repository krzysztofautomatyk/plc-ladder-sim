<script lang="ts">
  /** Which signals the drawing shows, and how many of them it has. */
  import Button from "../../../shared/components/Button.svelte";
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
  {#if signs.missing.length}<Button disabled={signs.mapping} title={t("Stawia sygnały przy urządzeniach z ekranów paneli, a resztę obok. Tego, co już ma miejsce, nie rusza.")} onclick={() => void signs.map()}>{signs.mapping ? t("Rozmieszczanie…") : t("Rozmieść automatycznie")}</Button>{/if}
  {#if signs.proposed}<span class="offer">{t("Propozycje: {0}", signs.proposed)} <Button onclick={() => editor.approve()}>{t("Zatwierdź wszystkie")}</Button></span>{/if}
  <span class="gap"></span>
  <Button active={signs.panel} aria-pressed={signs.panel} disabled={editor.editing} onclick={() => (signs.panel = !signs.panel)}><Icon name="search" size={12} /> {t("Sygnały i strefy")}</Button>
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
    font-size: 14px;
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
