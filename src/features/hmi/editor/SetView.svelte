<script lang="ts">
  /** One set of values: what its button writes, what is there now, and why each value is so. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { ORIGINS, type Origin, type PlantSetValue } from "../../sim7/plant";
  import { doubtful, MOST_VALUES, rowOf, ROWS, stops } from "../../sim7/sets";
  import { isAssumed, put } from "../../sim7/signals";
  import { s7 } from "../../sim7/s7.svelte";
  import { editor } from "./editor.svelte";
  import { sets } from "./sets.svelte";
  import { signs } from "../drawing/signs.svelte";
  import VarInput from "./VarInput.svelte";

  interface Props {
    id: string;
    /** Opens with its fields instead of the list. */
    editing?: boolean;
    /** Shows a variable with all that is known about it. */
    onvariable?: (name: string) => void;
  }
  let { id, editing = $bindable(false), onvariable }: Props = $props();

  const set = $derived(sets.one(id));
  const values = $derived(set?.values ?? []);
  $effect(() => s7.want(values.map((v) => v.to)));
  const rows = $derived(
    set ? values.map((v) => ({ v, now: s7.values.get(v.to), state: rowOf(set, v, { on: s7.on, reading: s7.values.get(v.to), problems: s7.problems, done: sets.done, scans: s7.status?.scans ?? 0 }) })) : [],
  );
  const wrong = $derived(rows.filter((r) => stops(r.state)).length);
  const changing = $derived(rows.filter((r) => r.state === "changes" || r.state === "driven").length);
  const gone = $derived(rows.some((r) => r.state === "gone"));
  const why = $derived(sets.closed(id));
  const safety = $derived(new Map(set ? sets.safety(set).map((s) => [s.to, s]) : []));
  const buttons = $derived(editor.screens.reduce((n, s) => n + (s.items ?? []).filter((i) => i.action?.do === "apply" && i.action.to === id).length, 0));
  const doubts = $derived(set ? doubtful(set) : 0);

  const save = (more: object, field = "") => set && sets.save(id, { ...set, ...more }, field && `set:${id}:${field}`);
  const change = (at: number, one: PlantSetValue | null) => save({ values: put(values, at, one) }, one && at < values.length ? String(at) : "");
  let fresh = $state(false);
  /** Takes what the CPU has now for all values of the set. */
  const takeNow = () => save({ values: values.map((v) => ({ ...v, value: s7.values.get(v.to)?.value ?? v.value })) });
</script>

{#if !set}
  <p class="bad">{t("Tego zestawu nie ma już w projekcie.")}</p>
{:else}
  {#if editing}
    <label class="field">{t("Nazwa")}<input type="text" maxlength="80" value={set.name ?? ""} onchange={(e) => save({ name: e.currentTarget.value.trim() }, "name")} /></label>
    <label class="field">{t("Opis")}<input type="text" maxlength="300" value={set.note ?? ""} onchange={(e) => save({ note: e.currentTarget.value.trim() }, "note")} /></label>
  {:else if set.note}<p>{set.note}</p>{/if}

  {#if set.proposed}
    <div class="offer">
      <p><b>{t("Propozycja.")}</b> {t("Przygotowało ją AI albo pochodzi z pliku. Sprawdź listę, zanim przycisk zacznie działać.")}</p>
      <button type="button" class="tia-btn tia-btn-primary" disabled={!values.length} onclick={() => void sets.approve(id)}>{t("Zatwierdź zestaw")}</button>
    </div>
  {/if}

  <div class="act">
    <button type="button" class="tia-btn tia-btn-primary" disabled={!!why || wrong > 0 || sets.busy} onclick={() => void sets.apply(id)}><Icon name="play" size={12} /> {t("Ustaw zmienne")}</button>
    {#if s7.on && s7.status?.set === id}<button type="button" class="tia-btn" disabled={sets.busy} title={t("Wpisuje wartości sprzed ustawienia; tego, co program już zrobił, nie cofa")} onclick={() => void sets.back()}><Icon name="undo" size={12} /> {t("Przywróć poprzednie")}</button>{/if}
    <button type="button" class="tia-btn" class:active={editing} aria-pressed={editing} onclick={() => ((editing = !editing), (fresh = false))}><Icon name="edit" size={12} /> {t("Edycja")}</button>
  </div>
  {#if why && !set.proposed}<p class="hint">{why}</p>
  {:else if wrong}<p class="bad">{t("Zestaw zapisuje się w całości albo wcale. Do poprawienia: {0}.", wrong)}</p>
  {:else if !why && s7.on}<p class="hint">{t("Zmiennych: {0}{1}. Wartości wpisują się raz i nie są wymuszane.", values.length, sets.done?.id === id ? "" : t(", zmieni się: {0}", changing))}</p>{/if}
  {#if gone}<p class="doubt">{t("Część zmiennych ma już inną wartość. Mógł ją wpisać program, instalacja albo Ty.")}</p>{/if}
  {#if safety.size}<p class="doubt"><Icon name="warning" size={12} /> {t("W zestawie są sygnały safety: {0}. Przed ustawieniem aplikacja zawsze o nie zapyta. Symulacja nic nie mówi o działaniu funkcji bezpieczeństwa.", safety.size)}</p>{/if}
  {#if doubts}<p class="doubt">{t("Założenia, których program nie potwierdza: {0}.", doubts)}</p>{/if}

  <ul class="rows">
    {#each rows as { v, now, state }, at (at)}
      {@const signal = signs.signal(v.to)}
      {@const safe = safety.get(v.to)}
      <li class:stop={stops(state)}>
        {#if editing}
          <VarInput single value={v.to} label={t("Zmienna {0}", at + 1)} onchange={(to) => change(at, { ...v, to })} />
          <div class="line">
            <label>{t("Wartość")}<input type="text" class="value" value={v.value} onchange={(e) => change(at, { ...v, value: e.currentTarget.value.trim() })} /></label>
            <label>{t("Skąd")}<select value={v.origin ?? ""} onchange={(e) => change(at, { ...v, origin: e.currentTarget.value as Origin })}>{#each Object.entries(ORIGINS()) as [k, label] (k)}<option value={k}>{label}</option>{/each}</select></label>
            <label class="check"><input type="checkbox" checked={isAssumed(v)} disabled={v.origin === "safety"} onchange={(e) => change(at, { ...v, assumed: e.currentTarget.checked })} /> {t("założenie")}</label>
            <button type="button" class="tia-btn" aria-label={t("Usuń {0}", v.to)} onclick={() => change(at, null)}>×</button>
          </div>
          <input type="text" aria-label={t("Dlaczego {0}", v.to)} placeholder={t("Dlaczego taka wartość")} value={v.note ?? ""} onchange={(e) => change(at, { ...v, note: e.currentTarget.value.trim() })} />
        {:else}
          <div class="head">
            {#if onvariable}<button type="button" class="link" title={t("Pokazuje sygnał i to, co go ustawia")} onclick={() => onvariable(v.to)}>{v.to}</button>{:else}<code>{v.to}</code>{/if}
            {#if safe}<span class="tag" title={safe.why}>{t("safety{0}", safe.guess ? "?" : "")}</span>{/if}
            {#if isAssumed(v)}<span class="tag">{t("założenie")}</span>{/if}
          </div>
          {#if signal}<small>{signal.address}{signal.comment ? ` · ${signal.comment}` : ""}</small>{/if}
          <div class="values">
            {#if s7.on}<span title={t("Teraz")}>{now?.value ?? "—"}</span><span aria-hidden="true">→</span>{/if}
            <b title={t("Po kliknięciu")}>{v.value}</b>
            {#if ROWS()[state]}<em class={state}>{ROWS()[state]}</em>{/if}
          </div>
          {#if v.note || v.origin}<small>{[v.note, v.origin ? t("pochodzi: {0}", ORIGINS()[v.origin] ?? v.origin) : ""].filter(Boolean).join(" · ")}</small>{/if}
        {/if}
      </li>
    {:else}<li class="hint">{t("Brak zmiennych. {0}", editing ? t("Dodaj pierwszą poniżej.") : t("Dodasz je przez „Edycja”."))}</li>{/each}
  </ul>

  {#if editing}
    {#if fresh}
      <div class="new"><VarInput single value="" label={t("Nowa zmienna")} onchange={(to) => (change(values.length, { to, value: s7.values.get(to)?.value ?? "TRUE" }) && (fresh = false))} /></div>
    {/if}
    <div class="act">
      <button type="button" class="tia-btn" disabled={values.length >= MOST_VALUES || fresh} onclick={() => (fresh = true)}><Icon name="plus" size={12} /> {t("Dodaj zmienną")}</button>
      {#if s7.on && values.length}<button type="button" class="tia-btn" title={t("Obecne wartości z symulacji staną się wartościami zestawu")} onclick={takeNow}>{t("Weź obecne wartości")}</button>{/if}
      <button type="button" class="tia-btn" onclick={() => void sets.remove(id, buttons)}><Icon name="trash" size={12} /> {t("Usuń zestaw")}</button>
    </div>
  {/if}
{/if}

<style>
  p {
    margin: 6px 0;
    line-height: 1.45;
  }
  small,
  .hint {
    color: var(--text-muted);
  }
  small {
    display: block;
    font-size: 11px;
    overflow-wrap: anywhere;
  }
  .bad {
    color: var(--red-text);
  }
  .doubt {
    color: var(--amber-text);
  }
  .offer {
    margin: 8px 0;
    padding: 8px 10px;
    border: 1px dashed var(--amber);
    border-radius: 6px;
    background: var(--amber-soft);
  }
  .offer p {
    margin-top: 0;
  }
  .act {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 8px 0;
  }
  .field {
    display: grid;
    gap: 2px;
    margin-bottom: 6px;
    color: var(--text-muted);
  }
  .rows {
    margin: 8px 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 6px 0;
    border-top: 1px solid var(--border);
  }
  li.stop {
    padding-left: 6px;
    border-left: 3px solid var(--red);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    align-items: baseline;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    text-align: left;
    cursor: pointer;
  }
  .link,
  code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }
  .link:hover {
    text-decoration: underline;
  }
  .tag {
    padding: 0 6px;
    border-radius: 999px;
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 10.5px;
    font-weight: 600;
  }
  .values {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 2px 0;
    font-family: var(--font-mono);
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }
  em {
    color: var(--text-muted);
    font-family: var(--font-sans, inherit);
    font-style: normal;
  }
  em.changes {
    color: var(--accent-text);
    font-weight: 600;
  }
  em.done {
    color: var(--green-text);
  }
  em.gone,
  em.driven {
    color: var(--amber-text);
  }
  em.missing,
  em.value,
  em.forced,
  em.twice {
    color: var(--red-text);
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: end;
    margin: 4px 0;
  }
  .line label:not(.check) {
    display: grid;
    gap: 2px;
    color: var(--text-muted);
    font-size: 11px;
  }
  .check {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding-bottom: 4px;
  }
  .value {
    width: 90px;
  }
  li > input,
  .field input {
    width: 100%;
  }
</style>
