<script lang="ts">
  /** All exercises, from the easiest, and which of them are done. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { levelOf } from "./scenes";
  import { exercises, EXERCISES, said, type Exercise } from "./exercises.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const LEVELS = $derived([
    { level: 1, name: t("Podstawy") },
    { level: 2, name: t("Czas, liczniki i pamięć") },
    { level: 3, name: t("Sekwencje i liczby") },
  ]);

  async function report() {
    const name = await dialogs.prompt({ title: t("Zapisz postępy"), label: t("Imię albo numer, zostaje tylko w pliku"), value: "", maxlength: 60 });
    if (name !== null) await exercises.report(name.trim());
  }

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
  {#each LEVELS as { level, name } (level)}
    {@const all = EXERCISES.filter((e) => levelOf(e) === level)}
    <h3>{name} <small>{t("{0} z {1}", all.filter((e) => exercises.passed.includes(e.id)).length, all.length)}</small></h3>
    <ol>
      {#each all as exercise (exercise.id)}
        {@const done = exercises.passed.includes(exercise.id)}
        {@const tries = plc.exerciseProgress[exercise.id]?.tries ?? 0}
        <li>
          <div>
            <strong>{said(exercise.title)}</strong>
            {#if done}<span class="done"><Icon name="check" size={12} /> {t("zrobione")}</span>{/if}
            {#if tries}<small>{t("Próby: {0}", tries)}</small>{/if}
            <p>{said(exercise.task)}</p>
          </div>
          <Button aria-label="{exercises.begun(exercise) ? t('Otwórz') : t('Zacznij')}: {said(exercise.title)}" onclick={() => open(exercise)}>
            {exercises.begun(exercise) ? t("Otwórz") : t("Zacznij")}
          </Button>
        </li>
      {/each}
    </ol>
  {/each}
  {#snippet footer()}
    <Button title={t("Tabela dla prowadzącego (CSV): poziom, próby i data zaliczenia")} onclick={() => void report()}><Icon name="download" size={16} /> {t("Zapisz postępy…")}</Button>
    <Button onclick={onClose}>{t("Zamknij")}</Button>
  {/snippet}
</Dialog>

<style>
  h3 {
    margin: 6px 0 0;
    font-size: 14px;
  }
  small {
    margin-left: 8px;
    color: var(--text-muted);
    font-weight: 400;
  }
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
