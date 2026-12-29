<script lang="ts">
  /** All exercises, from the easiest, and which of them are done. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { exercises, EXERCISES, said, type Exercise } from "./exercises.svelte";

  let { onClose }: { onClose: () => void } = $props();

  function open(exercise: Exercise) {
    onClose();
    void exercises.open(exercise);
  }
</script>

<Dialog
  title={t("Ćwiczenia")}
  subtitle={t("Zrobione: {0} z {1}. Każde ma własny projekt; program sprawdza symulator.", EXERCISES.filter((e) => exercises.passed.includes(e.id)).length, EXERCISES.length)}
  width={620}
  {onClose}
>
  <ol>
    {#each EXERCISES as exercise (exercise.id)}
      {@const done = exercises.passed.includes(exercise.id)}
      <li>
        <div>
          <strong>{said(exercise.title)}</strong>
          {#if done}<span class="done"><Icon name="check" size={12} /> {t("zrobione")}</span>{/if}
          <p>{said(exercise.task)}</p>
        </div>
        <Button aria-label="{exercises.begun(exercise) ? t('Otwórz') : t('Zacznij')}: {said(exercise.title)}" onclick={() => open(exercise)}>
          {exercises.begun(exercise) ? t("Otwórz") : t("Zacznij")}
        </Button>
      </li>
    {/each}
  </ol>
  {#snippet footer()}
    <Button onclick={onClose}>{t("Zamknij")}</Button>
  {/snippet}
</Dialog>

<style>
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 9px 0;
    border-bottom: 1px solid var(--border);
  }
  li:last-child {
    border-bottom: 0;
  }
  li > div {
    flex: 1;
    min-width: 0;
  }
  p {
    margin: 3px 0 0;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1.4;
  }
  .done {
    margin-left: 8px;
    color: var(--green-text);
    font-size: 14px;
    font-weight: 600;
  }
</style>
