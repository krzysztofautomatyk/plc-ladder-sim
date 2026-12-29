<script lang="ts">
  /** The task above the program, the check and its answer. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { exercises, said, verdictText } from "./exercises.svelte";

  let { onlist }: { onlist: () => void } = $props();

  const exercise = $derived(exercises.current);
  const result = $derived(exercises.result);
  const next = $derived(exercises.next);
  let hintOf = $state("");
</script>

{#if exercise}
  <section class="exercise" aria-label={t("Ćwiczenie")}>
    <div class="row">
      <strong>{t("Ćwiczenie: {0}", said(exercise.title))}{exercises.solved ? t(" (rozwiązanie)") : ""}</strong>
      <span class="space"></span>
      <button type="button" class="tia-btn tia-btn-primary" disabled={exercises.busy} onclick={() => void exercises.check()}>
        <Icon name="check" size={13} /> {t("Sprawdź")}
      </button>
      <button type="button" class="tia-btn" aria-expanded={hintOf === exercise.id} onclick={() => (hintOf = hintOf === exercise.id ? "" : exercise.id)}>{t("Podpowiedź")}</button>
      {#if exercises.solved}
        <button type="button" class="tia-btn" onclick={() => void exercises.open(exercise)}>{t("Wróć do zadania")}</button>
      {:else}
        <button type="button" class="tia-btn" title={t("Otwiera gotowy program w osobnym projekcie. Twój zostaje bez zmian.")} onclick={() => void exercises.open(exercise, true)}>{t("Pokaż rozwiązanie")}</button>
      {/if}
      <button type="button" class="tia-btn" onclick={onlist}>{t("Lista ćwiczeń")}</button>
    </div>
    <p>{said(exercise.task)}</p>
    {#if hintOf === exercise.id}<p class="hint">{said(exercise.hint)}</p>{/if}
    <div role="status">
      {#if result?.error}
        <p class="wrong">{t("Nie da się sprawdzić: {0}", result.error)}</p>
      {:else if result?.verdict?.passed}
        <p class="right">
          <Icon name="check" size={14} /> {t("Dobrze! Program przeszedł wszystkie kroki ({0}).", exercise.steps.length)}
          {#if next && !exercises.solved}<button type="button" class="tia-btn" onclick={() => void exercises.open(next)}>{t("Następne: {0}", said(next.title))}</button>{/if}
        </p>
      {:else if result?.verdict}
        <p class="wrong">{t("Krok {0} z {1}.", result.verdict.step + 1, exercise.steps.length)} {verdictText(exercise, result.verdict)}</p>
      {/if}
    </div>
  </section>
{/if}

<style>
  .exercise {
    flex-shrink: 0;
    max-height: 40%;
    overflow: auto;
    padding: 8px 14px;
    background: var(--bg-card);
    border-bottom: 1px solid var(--border);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .space {
    flex: 1;
  }
  p {
    margin: 6px 0 0;
    max-width: 90ch;
  }
  .hint {
    color: var(--text-muted);
  }
  .wrong,
  .right {
    padding: 6px 10px;
    border-left: 4px solid var(--tia-warn);
    background: var(--amber-soft);
  }
  .right {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    border-left-color: var(--green-text);
    background: var(--green-soft);
  }
</style>
