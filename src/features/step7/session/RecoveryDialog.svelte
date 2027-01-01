<script lang="ts">
  /** After a crash: what was typed in blocks and never applied. Closing it decides nothing. */
  import Button from "../../../shared/components/Button.svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import { localeTag, t } from "../../../shared/i18n/index.svelte";
  import { recovery } from "./recovery.svelte";

  const time = (at: string) => new Date(at).toLocaleString(localeTag());
</script>

<Dialog title={t("Odzyskać niezastosowane zmiany?")} alert width={480} onClose={() => recovery.postpone()}>
  <p>{t("Aplikacja została zamknięta, zanim te bloki trafiły do projektu. Odzyskane zmiany otworzą się do edycji i nie wejdą do sterownika, dopóki ich nie zastosujesz.")}</p>
  <ul>
    {#each recovery.offered as draft (draft.kind + draft.name)}
      <li><strong>{draft.name}</strong> <small>{time(draft.at)}</small></li>
    {/each}
  </ul>
  {#snippet footer()}
    <Button kind="danger" onclick={() => recovery.drop()}>{t("Usuń kopię")}</Button>
    <Button onclick={() => recovery.postpone()}>{t("Później")}</Button>
    <Button kind="primary" data-autofocus onclick={() => recovery.restore()}>{t("Odzyskaj")}</Button>
  {/snippet}
</Dialog>

<style>
  ul {
    max-height: 240px;
    margin: 0;
    padding-left: 20px;
    overflow: auto;
  }
  small {
    margin-left: 8px;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
