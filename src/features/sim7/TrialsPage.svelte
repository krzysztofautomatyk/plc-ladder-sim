<script lang="ts">
  /** Test scenarios: what is set, how long the program runs and what has to come out, with the result of the last run. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import VarInput from "../hmi/editor/VarInput.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { s7 } from "./s7.svelte";
  import { freshStep, MOST_STEPS, trialError, trialWrong, type Pair, type Trial, type TrialStep } from "./trials";
  import { trials } from "./trials.svelte";
  import { eventText } from "./words";

  const trial = $derived(trials.current);
  const found = $derived(trial && trials.resultOf(trial));
  const wrong = $derived(trial ? trialWrong(trial) : "");
  const done = $derived(trials.all.map((x) => trials.resultOf(x)).filter((r) => r && !r.old));
  const LISTS = $derived<[key: "set" | "force" | "expect", title: string, add: string][]>([
    ["set", t("Ustaw"), t("Dodaj zmienną")],
    ["force", t("Wymuś (pusta wartość zwalnia)"), t("Dodaj wymuszenie")],
    ["expect", t("Oczekiwane na końcu kroku"), t("Dodaj oczekiwaną wartość")],
  ]);

  const change = (more: Partial<Trial>) => trial && trials.put({ ...trial, ...more });
  const step = (at: number, more: Partial<TrialStep>) => change({ steps: trial!.steps.map((s, i) => (i === at ? { ...s, ...more } : s)) });
  function pair(at: number, key: "set" | "force" | "expect", row: number, next: Pair | null) {
    const list = trial!.steps[at]![key];
    step(at, { [key]: next ? list.map((p, i) => (i === row ? next : p)) : list.filter((_, i) => i !== row) });
  }
  function move(at: number, to: number) {
    const steps = [...trial!.steps];
    steps.splice(to, 0, ...steps.splice(at, 1));
    change({ steps });
  }
  /** What the Watch list shows now becomes what is expected. */
  function fromWatch(at: number) {
    const known = new Set(trial!.steps[at]!.expect.map(([name]) => name.toLowerCase()));
    const now = s7.list.flatMap((name): Pair[] => (known.has(name.toLowerCase()) || !s7.value(name) ? [] : [[name, s7.value(name)!.value]]));
    step(at, { expect: [...trial!.steps[at]!.expect, ...now] });
  }
  async function drop() {
    if (!trial) return;
    const agreed = await dialogs.confirm({ title: t("Usunąć scenariusz „{0}”?", trial.name), text: t("Tego nie można cofnąć."), confirmLabel: t("Usuń"), danger: true });
    if (agreed) trials.drop(trial.id);
  }
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("Scenariusze testów")}</h1>
    <p>{t("Każdy scenariusz zaczyna od wartości początkowych na osobnej kopii sterownika, w czasie wirtualnym. Symulacja w oknie pracuje dalej bez zmian. Blok trzeba najpierw zastosować.")}</p>
  </div>
  <div class="tia-actions">
    {#if trials.busy}
      <Button onclick={trials.cancel}><Icon name="stop" size={16} /> {t("Przerwij po tym scenariuszu")}</Button>
    {:else}
      <Button kind="primary" disabled={!trials.all.length} onclick={() => void trials.run(trials.all)}><Icon name="play" size={16} /> {t("Uruchom wszystkie")}</Button>
    {/if}
    <Button onclick={() => trials.add()}><Icon name="plus" size={16} /> {t("Nowy scenariusz")}</Button>
    <Button disabled={!done.length} title={t("Zapisuje wyniki do pliku w folderze Pobrane")} onclick={() => void trials.report()}><Icon name="download" size={16} /> {t("Zapisz raport")}</Button>
  </div>
</div>

{#if !trial}
  <p class="none">{t("Nie ma jeszcze scenariuszy. Scenariusz to kroki: ustaw zmienne, odczekaj, sprawdź wynik.")}</p>
{:else}
  <div class="work">
    <ul class="list" aria-label={t("Scenariusze testów")}>
      {#each trials.all as one (one.id)}
        {@const result = trials.resultOf(one)}
        <li>
          <button type="button" aria-current={one.id === trial.id} onclick={() => (trials.open = one.id)}>
            <span>{one.name}</span>
            <small class={trials.busy === one.id || !result || result.old ? "" : result.outcome.passed ? "good" : "bad"}>
              {trials.busy === one.id ? t("trwa…") : !result ? t("nie uruchomiono") : result.old ? t("wynik nieaktualny") : result.outcome.passed ? t("udany") : t("nieudany")}
            </small>
          </button>
        </li>
      {/each}
    </ul>
    <div class="one">
      <div class="row">
        <label class="name">{t("Nazwa")} <input type="text" value={trial.name} onchange={(e) => change({ name: e.currentTarget.value.trim() || trial.name })} /></label>
        <Button kind="primary" disabled={!!trials.busy || !!wrong} title={wrong} onclick={() => void trials.run([trial])}><Icon name="play" size={16} /> {t("Uruchom")}</Button>
        <Button onclick={() => trials.copy(trial)}><Icon name="copy" size={16} /> {t("Powiel")}</Button>
        <Button onclick={drop}><Icon name="trash" size={16} /> {t("Usuń")}</Button>
      </div>
      {#if wrong}<p class="hint">{wrong}</p>{/if}
      {#if found}
        <div class="result" class:good={found.outcome.passed && !found.old} class:bad={!found.outcome.passed && !found.old} role="status">
          <strong>{found.old ? t("Program albo scenariusz zmienił się od ostatniego uruchomienia.") : found.outcome.passed ? t("Scenariusz udany") : t("Scenariusz nieudany")}</strong>
          {#if found.outcome.error}<span>{trialError(found.outcome.error)}</span>{/if}
          {#each found.outcome.events as e, i (i)}<span>{eventText(e)}{#if e.block}{" "}<button type="button" class="link" onclick={() => mirror.goTo(e.block)}>{e.block}</button>{/if}</span>{/each}
        </div>
      {/if}
      {#each trial.steps as s, at (at)}
        {@const result = found && !found.old ? found.outcome.steps[at] : undefined}
        <section aria-label={t("Krok {0}", at + 1)}>
          <header>
            <strong>{t("Krok {0}", at + 1)}</strong>
            <input type="text" class="title" placeholder={t("opis kroku")} aria-label={t("Opis kroku {0}", at + 1)} value={s.title} onchange={(e) => step(at, { title: e.currentTarget.value })} />
            <label>{t("Czas, ms")} <input type="number" min="1" step="100" value={s.runMs} onchange={(e) => step(at, { runMs: Math.max(1, Math.round(e.currentTarget.valueAsNumber || 1)) })} /></label>
            {#if result}<span class={result.passed ? "good" : "bad"}>{result.passed ? t("OK") : t("NIE")}</span>{/if}
            <Button aria-label={t("Przesuń wyżej")} title={t("Przesuń wyżej")} disabled={!at} onclick={() => move(at, at - 1)}><Icon name="arrow-up" size={16} /></Button>
            <Button aria-label={t("Przesuń niżej")} title={t("Przesuń niżej")} disabled={at === trial.steps.length - 1} onclick={() => move(at, at + 1)}><Icon name="arrow-down" size={16} /></Button>
            <Button aria-label={t("Usuń krok {0}", at + 1)} title={t("Usuń krok {0}", at + 1)} onclick={() => change({ steps: trial.steps.filter((_, i) => i !== at) })}><Icon name="trash" size={16} /></Button>
          </header>
          {#if s7.plan?.start?.length}
            <label class="launch"><input type="checkbox" checked={s.launch} onchange={(e) => step(at, { launch: e.currentTarget.checked })} /> {t("Na początku naciśnij przyciski rozruchu")}</label>
          {/if}
          <div class="lists">
            {#each LISTS as [key, title, add] (key)}
              <div>
                <h3>{title}</h3>
                {#each s[key] as [name, value], row (row)}
                  {@const failed = key === "expect" ? result?.failed.find((f) => f.name === name.trim()) : undefined}
                  <div class="pair" class:failed={!!failed}>
                    <VarInput single value={name} label={t("Zmienna")} onchange={(to) => pair(at, key, row, [to, value])} />
                    <input type="text" class="value" aria-label={t("Wartość {0}", name)} placeholder={key === "force" ? t("zwolnij") : "TRUE"} {value} onchange={(e) => pair(at, key, row, [name, e.currentTarget.value])} />
                    <Button aria-label={t("Usuń {0}", name)} onclick={() => pair(at, key, row, null)}>×</Button>
                    {#if failed}<small class="bad">{t("jest {0}", failed.actual)}</small>{/if}
                  </div>
                {/each}
                <div class="row">
                  <Button onclick={() => step(at, { [key]: [...s[key], ["", key === "force" ? "" : "TRUE"]] })}><Icon name="plus" size={12} /> {add}</Button>
                  {#if key === "expect" && s7.on && s7.list.length}<Button title={t("Dopisuje obecne wartości z listy Watch jako oczekiwane")} onclick={() => fromWatch(at)}>{t("Weź z Watch")}</Button>{/if}
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/each}
      <Button disabled={trial.steps.length >= MOST_STEPS} onclick={() => change({ steps: [...trial.steps, freshStep()] })}><Icon name="plus" size={16} /> {t("Dodaj krok")}</Button>
    </div>
  </div>
{/if}

<style>
  .none,
  .hint {
    margin: 0;
    color: var(--text-muted);
  }
  .none {
    padding: 16px;
  }
  .work {
    display: grid;
    grid-template-columns: minmax(160px, 240px) minmax(0, 1fr);
    gap: 16px;
    padding: 12px 16px;
    font-size: 14px;
  }
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .list button {
    display: grid;
    gap: 2px;
    width: 100%;
    padding: 8px 10px;
    border: 0;
    border-left: 3px solid transparent;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .list button:hover {
    background: var(--bg-hover);
  }
  .list button[aria-current="true"] {
    border-left-color: var(--accent);
    background: var(--bg-card);
  }
  .one {
    display: grid;
    gap: 12px;
    justify-items: start;
    min-width: 0;
  }
  .one > section,
  .one > .result,
  .one > .row {
    width: 100%;
    box-sizing: border-box;
  }
  .row,
  header,
  .pair {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .name,
  .title {
    flex: 1;
    min-width: 140px;
  }
  .name {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .name input {
    flex: 1;
    min-width: 0;
  }
  section {
    display: grid;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  .lists {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 12px 20px;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .pair {
    margin-bottom: 6px;
  }
  .value {
    width: 90px;
  }
  input[type="number"] {
    width: 90px;
  }
  .failed {
    outline: 1px solid var(--red);
    outline-offset: 3px;
  }
  .result {
    display: grid;
    gap: 4px;
    padding: 8px 12px;
    border-left: 4px solid var(--border-strong);
    background: var(--bg-card);
  }
  .result.good {
    border-left-color: var(--green);
    color: var(--text);
  }
  .result.bad {
    border-left-color: var(--red);
    color: var(--text);
  }
  small {
    font-size: 12px;
    color: var(--text-muted);
  }
  .good {
    color: var(--green-text);
  }
  .bad {
    color: var(--red-text);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  @media (max-width: 1000px) {
    .work {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
