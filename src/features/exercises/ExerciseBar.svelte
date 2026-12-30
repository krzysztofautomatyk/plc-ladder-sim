<script lang="ts">
  /** The task above the program, the check and its answer. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import ExerciseScene from "./ExerciseScene.svelte";
  import { exercises, said, verdictText } from "./exercises.svelte";

  let { onlist }: { onlist: () => void } = $props();

  const exercise = $derived(exercises.current);
  const result = $derived(exercises.result);
  const next = $derived(exercises.next);
  let hintOf = $state("");
  /** Open at first where there is room for it and the program. */
  let drawn = $state(typeof window === "undefined" || window.innerHeight >= 800);
</script>

{#if exercise}
  <section class="exercise" aria-label={t("Ćwiczenie")}>
    <div class="row">
      <strong>{t("Ćwiczenie: {0}", said(exercise.title))}{exercises.solved ? t(" (rozwiązanie)") : ""}</strong>
      <span class="space"></span>
      <Button kind="primary" disabled={exercises.busy} onclick={() => void exercises.check()}>
        <Icon name="check" size={16} /> {t("Sprawdź")}
      </Button>
      <Button aria-expanded={hintOf === exercise.id} onclick={() => (hintOf = hintOf === exercise.id ? "" : exercise.id)}>{t("Podpowiedź")}</Button>
      <Button aria-expanded={drawn} onclick={() => (drawn = !drawn)}>{t("Maszyna")}</Button>
      {#if exercises.solved}
        <Button onclick={() => void exercises.open(exercise)}>{t("Wróć do zadania")}</Button>
      {:else}
        <Button title={t("Otwiera gotowy program w osobnym projekcie. Twój zostaje bez zmian.")} onclick={() => void exercises.open(exercise, true)}>{t("Pokaż rozwiązanie")}</Button>
      {/if}
      <Button onclick={onlist}>{t("Lista ćwiczeń")}</Button>
    </div>
    <p>{said(exercise.task)}</p>
    {#if hintOf === exercise.id}<p class="hint">{said(exercise.hint)}</p>{/if}
    {#if drawn}<ExerciseScene {exercise} />{/if}
    <div role="status">
      {#if result?.error}
        <p class="wrong">{t("Nie da się sprawdzić: {0}", result.error)}</p>
      {:else if result?.verdict?.passed}
        <p class="right">
          <Icon name="check" size={16} /> {t("Dobrze! Program przeszedł wszystkie kroki ({0}).", exercise.steps.length)}
          {#if next && !exercises.solved}<Button onclick={() => void exercises.open(next)}>{t("Następne: {0}", said(next.title))}</Button>{/if}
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
    max-height: 46%;
    overflow: auto;
    padding: 8px 14px;
    background: var(--bg-card);
    border-bottom: 1px solid var(--border);
    font-size: 14px;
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
