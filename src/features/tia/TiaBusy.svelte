<script lang="ts">
  /** What TIA Portal is doing now, how long it still takes, and the button to stop it. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { tia } from "./tia.svelte";
  import { leftText } from "./tiaProgress";
</script>

{#if tia.busy}
  <div class="busy" role="status">
    <span class="spinner"></span>
    <span class="now">{tia.stopping ? t("Przerywanie, TIA Portal kończy bieżący krok") : tia.busy}…</span>
    {#if tia.progress?.left != null}<span class="muted">{t("{0} do końca tego etapu", leftText(tia.progress.left))}</span>{/if}
    {#if tia.reading}<Button disabled={tia.stopping} onclick={() => void tia.stopReading()}>{t("Przerwij")}</Button>{/if}
    {#if tia.progress}<progress max={tia.progress.of} value={tia.progress.at - 1} aria-label={t("Postęp")}></progress>{/if}
  </div>
{/if}

<style>
  .busy {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 10px;
    align-items: center;
    margin: 0;
    padding: 10px 14px;
    border: 1px solid var(--accent);
    background: var(--accent-soft);
    font-size: 14px;
  }
  .now {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .muted {
    color: var(--text-muted);
  }
  progress {
    flex-basis: 100%;
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }
  .spinner {
    width: 14px;
    height: 14px;
    border: 2px solid var(--accent);
    border-top-color: transparent;
    border-radius: 50%;
    animation: turn 0.9s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
</style>
