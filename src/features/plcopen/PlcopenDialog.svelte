<script lang="ts">
  /** What a transfer over PLCopen XML has left out or changed. */
  import Button from "../../shared/components/Button.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plcopen } from "./plcopen.svelte";

  const close = () => (plcopen.told = null);
  const LEVELS = $derived({ error: t("BŁĄD"), warning: t("UWAGA"), info: t("INFO") });
  const BADGES = { error: "fault", warning: "warn", info: "" };
</script>

{#if plcopen.told}
  <Dialog title={plcopen.told.title} subtitle={plcopen.told.about} width={680} onClose={close}>
    <div class="scroll">
      <table class="tia-table">
        <thead><tr><th></th><th>{t("Gdzie")}</th><th>{t("Co")}</th></tr></thead>
        <tbody>
          {#each plcopen.told.findings as f, i (i)}
            <tr><td><span class="tia-badge {BADGES[f.level]}">{LEVELS[f.level]}</span></td><td>{f.at}</td><td>{f.message}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#snippet footer()}<Button kind="primary" onclick={close}>{t("Zamknij")}</Button>{/snippet}
  </Dialog>
{/if}

<style>
  .scroll {
    max-height: 50vh;
    overflow: auto;
    border: 1px solid var(--border);
  }
</style>
