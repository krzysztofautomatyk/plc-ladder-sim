<script lang="ts">
  /** Shown while the PLC runs and the editor has another program than the PLC. */
  import Button from "../../../shared/components/Button.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { dialogs } from "../../../shared/stores/dialogs.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";

  const running = $derived(plc.status?.run_state === "run");

  async function discard() {
    const yes = await dialogs.confirm({
      title: t("Porzucić zmiany?"),
      text: t("Program wróci do wersji, którą wykonuje sterownik. Cofnij przywraca zmiany."),
      confirmLabel: t("Porzuć zmiany"),
      danger: true,
    });
    if (yes) plc.discardOnline();
  }
</script>

{#if running && plc.logicBehind}
  <div class="online" class:refused={!!plc.compileError}>
    <Icon name="warning" size={16} />
    {#if plc.compileError}
      <span role="alert"><strong>{t("Nie zastosowano. Sterownik działa na poprzedniej wersji.")}</strong> {plc.compileError.text}</span>
    {:else}
      <span role="status"><strong>{t("Sterownik wykonuje starszą wersję programu.")}</strong> {t("Zastosuj wgrywa zmiany bez zatrzymania, jeżeli przejdą próbę na kopii.")}</span>
    {/if}
    <div class="actions">
      <Button kind="primary" disabled={plc.busy} onclick={() => void plc.pushProgram()}><Icon name="check" size={16} /> {t("Zastosuj")}</Button>
      <Button disabled={plc.busy || !plc.canDiscardOnline} onclick={() => void discard()}><Icon name="undo" size={16} /> {t("Porzuć zmiany")}</Button>
    </div>
  </div>
{/if}

<style>
  .online {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    padding: 5px 10px;
    border-bottom: 1px solid var(--amber);
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 14px;
    flex-shrink: 0;
  }
  .refused {
    border-color: var(--red);
    background: var(--red-soft);
    color: var(--red-text);
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-left: auto;
  }
</style>
