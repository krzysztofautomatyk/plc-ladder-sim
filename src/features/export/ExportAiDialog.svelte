<script lang="ts">
  /** What goes into the file for an AI chat. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import { labelOf, mirror } from "../mirror/mirror.svelte";
  import { exportAi } from "./exportAi.svelte";

  const block = $derived(exportAi.item === null ? undefined : mirror.items.get(exportAi.item));
  let only = $state(exportAi.item !== null);
  let panels = $state(false);
  const hasPanels = $derived(!!mirror.index?.panels?.length);
</script>

<Dialog title={t("Eksport dla AI")} onClose={() => (exportAi.open = false)}>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      void exportAi.save(only && !!block, panels);
    }}
  >
    <p>
      {t("Jeden plik tekstowy (.md) z kodem, zmiennymi, adresami, wartościami startowymi i komentarzami. Załącz go w ChatGPT, Claude, Gemini albo w innym AI i zadaj pytanie.")}
    </p>
    {#if block}
      <label><input type="radio" name="scope" checked={only} onchange={() => (only = true)} /> {t("Blok {0} i wszystko, czego używa", labelOf(block))}</label>
      <label><input type="radio" name="scope" checked={!only} onchange={() => (only = false)} /> {t("Cały program")}</label>
    {/if}
    {#if hasPanels}
      <label><input type="checkbox" bind:checked={panels} disabled={only && !!block} /> {t("Także panele HMI: ekrany, tagi i alarmy")}</label>
    {/if}
    <p class="warn">{t("Plik zawiera kod projektu. Po wysłaniu do AI w internecie opuszcza ten komputer, więc sprawdź, czy wolno Ci go udostępnić.")}</p>
    {#if exportAi.error}<p class="fault-banner" role="alert">{exportAi.error}</p>{/if}
    <p>
      <Button type="submit" kind="primary" disabled={exportAi.busy}>{exportAi.busy ? t("Przygotowuję…") : t("Zapisz plik")}</Button>
      <Button onclick={() => (exportAi.open = false)}>{t("Anuluj")}</Button>
    </p>
  </form>
</Dialog>

<style>
  form {
    display: grid;
    gap: 10px;
    max-width: 460px;
  }
  p {
    margin: 0;
  }
  .warn {
    color: var(--tia-muted);
  }
</style>
