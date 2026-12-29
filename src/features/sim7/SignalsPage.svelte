<script lang="ts">
  /** The signals of the simulation: what has to be there, what one works with, and why nothing moves. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import OfferBar from "../hmi/OfferBar.svelte";
  import { exportScene, importScene } from "../hmi/sceneFiles";
  import { keyOf } from "../hmi/signals";
  import { sets } from "../hmi/editor/sets.svelte";
  import SetView from "../hmi/editor/SetView.svelte";
  import { signs } from "../hmi/drawing/signs.svelte";
  import VarInput from "../hmi/editor/VarInput.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { ORIGINS, type Origin, type PlantControl, type PlantInitial, type PlantPlan, type PlantPress, type PlantReady } from "./plant";
  import { s7 } from "./s7.svelte";
  import { scene } from "./scene.svelte";
  import { assumptions, grouped, isAssumed, put, same, standing, type Standing } from "./signals";
  import SimValue from "./SimValue.svelte";
  import Trace from "./Trace.svelte";

  const plan = $derived(s7.plan);
  let editing = $state(false);
  /** The set that was added just now. */
  let opened = $state("");
  let search = $state("");
  const wanted = $derived(search.trim().toLowerCase());

  const initial = $derived(plan?.initial ?? []);
  const controls = $derived(plan?.controls ?? []);
  const ready = $derived(plan?.ready ?? []);
  const presses = $derived(plan?.start ?? []);
  const doubts = $derived(assumptions(plan));
  const driven = $derived(new Set((plan?.links ?? []).map((l) => l.to)));

  $effect(() => void signs.follow(mirror.id));
  $effect(() => s7.want([...initial, ...controls, ...presses].map((x) => x.to)));
  $effect(() => s7.wantSaid(ready.map((r) => r.when), true));
  // Nothing may stay pressed when the page goes.
  $effect(() => {
    const letGo = () => s7.letGo();
    window.addEventListener("blur", letGo);
    return () => {
      window.removeEventListener("blur", letGo);
      letGo();
    };
  });

  const since = $derived(s7.launched === null || !s7.status ? null : s7.status.nowMs - s7.launched);
  const steps = $derived(ready.map((r) => ({ r, said: s7.said.get(r.when), how: s7.on ? standing(r, s7.said.get(r.when), since) : ("unknown" as Standing) })));
  const first = $derived(steps.find((s) => s.how === "no"));
  const moves = $derived(s7.on && steps.length > 0 && steps.every((s) => s.how === "yes"));
  const names = (how: Standing) => ({ yes: t("spełnione"), no: "brakuje", later: t("po rozruchu"), unknown: "nieznane" })[how];

  type List = "initial" | "controls" | "ready" | "start";
  function save(more: Partial<PlantPlan>, kind = "") {
    const next: PlantPlan = { ...(plan ?? { name: "Instalacja", spacing: 1 }), ...more };
    void scene.set({ plant: JSON.stringify(next), hmi: scene.texts.hmi }, kind);
  }
  const change = <T,>(list: List, all: T[], at: number, one: T | null) => save({ [list]: put(all, at, one) }, one === null || at >= all.length ? "" : `${list}:${at}`);

  /** A signal that nobody sets gets its value from the beginning, and right now. */
  function addInitial(to: string, value: string) {
    save({ initial: [...initial, { to, value, label: "", origin: "", assumed: true, note: t("dodane ze strony „Dlaczego linia nie rusza”") }] });
    void s7.write(to, value);
  }

  const found = <T extends { to?: string; label?: string; group?: string }>(list: T[]) =>
    grouped(list)
      .map((g) => ({ ...g, all: g.all.filter(({ one }) => !wanted || `${one.to} ${one.label} ${one.group}`.toLowerCase().includes(wanted)) }))
      .filter((g) => g.all.length);
  const changed = (i: PlantInitial) => {
    const now = s7.value(i.to);
    return !!now && !same(now.value, i.value);
  };
  const differing = $derived(s7.on ? initial.filter(changed).length : 0);
</script>

{#snippet line(name: string)}
  {#if signs.spots.has(keyOf(name))}{" "}<button type="button" class="line" title={t("Pokazuje ten sygnał na wizualizacji")} onclick={() => signs.show(name)}>{t("Pokaż na linii")}</button>{/if}
{/snippet}

<OfferBar />
<div class="tia-page-header">
  <div>
    <h1>{t("Sygnały")}</h1>
    <p>{t("Co musi być włączone, żeby linia ruszyła, i czym się ją obsługuje. Zapisuje się w projekcie.")}</p>
  </div>
  <div class="tia-actions">
    {#if s7.on && presses.length}<button type="button" class="tia-btn tia-btn-primary" disabled={s7.status?.state === "fault"} onclick={() => void s7.launch()}><Icon name="play" size={13} /> {t("Rozruch linii")}</button>{/if}
    {#if s7.on && initial.length}<button type="button" class="tia-btn" disabled={!differing} title={t("Wpisuje jeszcze raz wartości z listy „Muszą być od początku”")} onclick={() => void s7.startValues()}><Icon name="refresh" size={13} /> {t("Przywróć początkowe")}</button>{/if}
    <button type="button" class="tia-btn" class:active={editing} aria-pressed={editing} onclick={() => (editing = !editing)}><Icon name="edit" size={13} /> {t("Edycja")}</button>
    <button type="button" class="tia-btn" aria-label={t("Cofnij")} title={t("Cofnij")} disabled={!scene.canUndo} onclick={() => void scene.undo()}><Icon name="undo" size={13} /></button>
    <button type="button" class="tia-btn" aria-label={t("Ponów")} title={t("Ponów")} disabled={!scene.canRedo} onclick={() => void scene.redo()}><Icon name="redo" size={13} /></button>
    <button type="button" class="tia-btn" onclick={() => void exportScene()}><Icon name="download" size={13} /> {t("Eksportuj…")}</button>
    <label class="tia-btn"><Icon name="folder-open" size={13} /> {t("Importuj…")}<input type="file" accept=".json" onchange={importScene} /></label>
  </div>
</div>

{#if doubts.all}
  <p class="doubts" class:safety={doubts.safety > 0}>
    <Icon name="warning" size={14} />
    <span>{t("Założenia, których program nie potwierdza: {0}{1}", doubts.all, doubts.safety ? t(", w tym dotyczące Safety: {0}. Symulacja niczego nie mówi o działaniu funkcji bezpieczeństwa.", doubts.safety) : ".")}</span>
  </p>
{/if}
{#if !plan && !editing}
  <div class="none">
    <p>{t("Ten projekt nie ma jeszcze opisanych sygnałów. Może je ustalić AI podłączone przez MCP z pełnym dostępem, na przykład na prośbę:")}</p>
    <blockquote>{t("Przeanalizuj otwarty projekt S7 i ustal, jakie sygnały muszą być włączone, żeby linia ruszyła. Zapisz je w scenie i sprawdź próbą.")}</blockquote>
    <p>{t("Możesz też wpisać je samodzielnie przez „Edycja” albo wczytać plik od kolegi.")}</p>
  </div>
{:else}
  {#if !s7.on}<p class="none">{t("Kliknij „Symuluj program” na pasku powyżej, aby zobaczyć bieżące wartości.")}</p>{/if}

  <section>
    <h2>{t("Dlaczego linia nie rusza")} {#if moves}<span class="good">{t("Wszystko spełnione")}</span>{/if}</h2>
    {#if first}
      <p class="first"><b>{t("Najpierw: {0}.", first.r.label)}</b> {first.r.hint ?? ""}{#if first.said?.missing.length}{t("{0}Brakuje:", " ")} {#each first.said.missing.slice(0, 4) as m, i (i)}{i ? ", " : ""}<code>{m.name}</code> {t("(jest {0}, ma być {1})", m.value, m.wanted)}{/each}.{/if}</p>
    {/if}
    {#if steps.length}
      <ol>
        {#each steps as { r, said, how }, i (i)}
          <li class={how}>
            {#if editing}
              <div class="form">
                <label>{t("Co")}<input type="text" value={r.label} onchange={(e) => change<PlantReady>("ready", ready, i, { ...r, label: e.currentTarget.value })} /></label>
                <div class="cell">{t("Warunek")}<VarInput value={r.when} label={t("Warunek: {0}", r.label)} onchange={(when) => change<PlantReady>("ready", ready, i, { ...r, when })} /></div>
                <label>{t("Podpowiedź")}<input type="text" value={r.hint ?? ""} onchange={(e) => change<PlantReady>("ready", ready, i, { ...r, hint: e.currentTarget.value })} /></label>
                <label class="small">{t("Po rozruchu, ms")}<input type="number" min="0" step="500" value={r.withinMs ?? 0} onchange={(e) => change<PlantReady>("ready", ready, i, { ...r, withinMs: Math.max(0, Math.round(e.currentTarget.valueAsNumber || 0)) })} /></label>
                <button type="button" class="tia-btn" aria-label={t("Usuń warunek {0}", r.label)} onclick={() => change("ready", ready, i, null)}>×</button>
              </div>
            {:else}
              <i class="lamp" title={names(how)}></i>
              <div>
                <b>{r.label}</b> <small>{names(how)}</small>
                {#if how === "no" && r.hint}<p>{r.hint}</p>{/if}
                {#if said?.error}<p class="bad">{t("Warunek nie pasuje do programu: {0}", said.error)}</p>{/if}
                {#if how === "no" && said?.missing.length}
                  <Trace missing={said.missing} onset={addInitial} />
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ol>
    {:else if !editing}<p class="none">{t("Nie opisano warunków startu.")}</p>{/if}
    {#if editing}<button type="button" class="tia-btn" onclick={() => change<PlantReady>("ready", ready, ready.length, { label: t("Nowy warunek"), when: "", withinMs: 0 })}><Icon name="plus" size={12} /> {t("Dodaj warunek")}</button>{/if}
  </section>

  <section>
    <h2>{t("Obsługa")} <small>{t("sygnały, którymi operujesz w czasie pracy")}</small></h2>
    {#each grouped(controls) as g (g.group)}
      {#if g.group}<h3>{g.group}</h3>{/if}
      {#if editing}
        {#each g.all as { one: c, at } (at)}
          <div class="form">
            <label>{t("Podpis")}<input type="text" value={c.label ?? ""} onchange={(e) => change<PlantControl>("controls", controls, at, { ...c, label: e.currentTarget.value })} /></label>
            <div class="cell">{t("Zmienna")}<VarInput single value={c.to} label={t("Zmienna: {0}", c.label ?? '')} onchange={(to) => change<PlantControl>("controls", controls, at, { ...c, to })} /></div>
            <label class="small">{t("Rodzaj")}
              <select value={c.mode || "switch"} onchange={(e) => change<PlantControl>("controls", controls, at, { ...c, mode: e.currentTarget.value as PlantControl["mode"] })}><option value="switch">{t("przełącznik")}</option><option value="button">{t("przycisk")}</option><option value="value">{t("wartość")}</option></select>
            </label>
            <label class="small">{t("Grupa")}<input type="text" value={c.group ?? ""} onchange={(e) => change<PlantControl>("controls", controls, at, { ...c, group: e.currentTarget.value })} /></label>
            {#if c.mode === "value"}<label class="small">{t("Jednostka")}<input type="text" value={c.unit ?? ""} onchange={(e) => change<PlantControl>("controls", controls, at, { ...c, unit: e.currentTarget.value })} /></label>
            {:else}<label class="check"><input type="checkbox" checked={!!c.inverted} onchange={(e) => change<PlantControl>("controls", controls, at, { ...c, inverted: e.currentTarget.checked })} /> {t("rozwierny")}</label>{/if}
            <button type="button" class="tia-btn" aria-label={t("Usuń {0}", c.label ?? c.to)} onclick={() => change("controls", controls, at, null)}>×</button>
          </div>
        {/each}
      {:else}
        <div class="panel">
          {#each g.all as { one: c, at } (at)}
            {@const now = s7.on ? s7.value(c.to) : null}
            {@const high = now?.value === "TRUE"}
            {@const on = high !== !!c.inverted}
            <div class="control" title="{c.to}{c.note ? `\n${c.note}` : ''}">
              <span>{c.label || c.to}{#if driven.has(c.to)}<small class="bad" title={t("Powiązanie na stronie Instalacja nadpisuje tę zmienną")}> {t("ustawia ją powiązanie")}</small>{/if}{@render line(c.to)}</span>
              {#if c.mode === "value"}<span class="number"><SimValue name={c.to} /> {c.unit ?? ""}</span>
              {:else if c.mode === "button"}
                <button
                  type="button"
                  class="push"
                  class:on={!!now && on}
                  disabled={!now}
                  onpointerdown={(e) => {
                    if (e.button) return;
                    e.currentTarget.setPointerCapture(e.pointerId);
                    void s7.press(c.to, c.inverted ? "FALSE" : "TRUE");
                  }}
                  onpointerup={() => s7.letGo(c.to)}
                  onpointercancel={() => s7.letGo(c.to)}
                  onkeydown={(e) => {
                    if (e.repeat || (e.key !== " " && e.key !== "Enter")) return;
                    e.preventDefault();
                    void s7.press(c.to, c.inverted ? "FALSE" : "TRUE");
                  }}
                  onkeyup={() => s7.letGo(c.to)}
                  onblur={() => s7.letGo(c.to)}>{t("Naciśnij")}</button
                >
              {:else}
                <button type="button" class="switch" role="switch" class:on={!!now && on} aria-checked={!!now && on} aria-label={c.label || c.to} disabled={!now} onclick={() => void s7.write(c.to, high ? "FALSE" : "TRUE")}><i></i></button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else}{#if !editing}<p class="none">{t("Nie opisano sygnałów obsługi.")}</p>{/if}{/each}
    {#if editing}<button type="button" class="tia-btn" onclick={() => change<PlantControl>("controls", controls, controls.length, { to: "", label: t("Nowy sygnał"), mode: "switch" })}><Icon name="plus" size={12} /> {t("Dodaj sygnał obsługi")}</button>{/if}
  </section>

  <section>
    <h2>
      {t("Muszą być od początku")} <small>{t("wartości wpisywane przy każdym starcie sterownika: {0}{1}", initial.length, differing ? t("; teraz inne: {0}", differing) : "")}</small>
      {#if initial.length > 12}<input type="search" placeholder={t("Filtruj…")} aria-label={t("Filtruj sygnały")} bind:value={search} />{/if}
    </h2>
    {#if initial.length}
      <table class="tia-table">
        <thead><tr><th>{t("Sygnał")}</th><th>{t("Zmienna")}</th><th>{t("Na początku")}</th><th>{t("Teraz")}</th><th>{t("Skąd pochodzi")}</th><th></th></tr></thead>
        <tbody>
          {#each found(initial) as g (g.group)}
            {#if g.group}<tr class="group"><td colspan="6">{g.group}</td></tr>{/if}
            {#each g.all as { one: i, at } (at)}
              {@const off = s7.on && changed(i)}
              <tr class:off>
                {#if editing}
                  <td><input type="text" aria-label={t("Podpis")} value={i.label ?? ""} onchange={(e) => change<PlantInitial>("initial", initial, at, { ...i, label: e.currentTarget.value })} /><input type="text" class="under" aria-label={t("Grupa")} placeholder={t("Grupa")} value={i.group ?? ""} onchange={(e) => change<PlantInitial>("initial", initial, at, { ...i, group: e.currentTarget.value })} /></td>
                  <td><VarInput single value={i.to} label={t("Zmienna {0}", i.label ?? '')} onchange={(to) => change<PlantInitial>("initial", initial, at, { ...i, to })} /></td>
                  <td><input type="text" class="value" aria-label={t("Wartość początkowa {0}", i.to)} value={i.value} onchange={(e) => change<PlantInitial>("initial", initial, at, { ...i, value: e.currentTarget.value.trim() })} /></td>
                  <td><SimValue name={i.to} /></td>
                  <td>
                    <select aria-label={t("Skąd pochodzi {0}", i.to)} value={i.origin ?? ""} onchange={(e) => change<PlantInitial>("initial", initial, at, { ...i, origin: e.currentTarget.value as Origin })}>{#each Object.entries(ORIGINS()) as [k, label] (k)}<option value={k}>{label}</option>{/each}</select>
                    <label class="check"><input type="checkbox" checked={isAssumed(i)} disabled={i.origin === "safety"} title={i.origin === "safety" ? t("Sygnał zastępujący Safety jest zawsze założeniem") : ""} onchange={(e) => change<PlantInitial>("initial", initial, at, { ...i, assumed: e.currentTarget.checked })} /> {t("założenie")}</label>
                  </td>
                  <td><button type="button" class="tia-btn" aria-label={t("Usuń {0}", i.to)} onclick={() => change("initial", initial, at, null)}>×</button></td>
                {:else}
                  <td>{i.label || "—"}{#if i.note}<small class="note">{i.note}</small>{/if}</td>
                  <td><code>{i.to}</code>{@render line(i.to)}</td>
                  <td><code>{i.value}</code></td>
                  <td>{#if s7.on}{#if s7.value(i.to)}<SimValue name={i.to} />{:else}<small class="bad">{t("nie ma jej w programie")}</small>{/if}{/if}</td>
                  <td>{ORIGINS()[i.origin ?? ""] ?? i.origin}{#if isAssumed(i)}<span class="tag" title={t("Program tego nie potwierdza")}>{t("założenie")}</span>{/if}</td>
                  <td>{#if off}<button type="button" class="tia-btn" title={t("Obecna wartość stanie się początkową")} onclick={() => change<PlantInitial>("initial", initial, at, { ...i, value: s7.value(i.to)?.value ?? i.value })}>{t("Zapisz obecną")}</button>{/if}</td>
                {/if}
              </tr>
            {/each}
          {/each}
        </tbody>
      </table>
    {:else if !editing}<p class="none">{t("Żaden sygnał nie ma ustalonej wartości początkowej.")}</p>{/if}
    {#if editing}<button type="button" class="tia-btn" onclick={() => change<PlantInitial>("initial", initial, initial.length, { to: "", value: "TRUE", label: t("Nowy sygnał") })}><Icon name="plus" size={12} /> {t("Dodaj sygnał")}</button>{/if}
  </section>

  <section>
    <h2>{t("Zestawy zmiennych")} <small>{t("wiele wartości jednym przyciskiem na wizualizacji, wpisanych raz")}</small></h2>
    {#each sets.all as s (s.id)}
      <details open={signs.set === s.id || opened === s.id}>
        <summary>{s.name || s.id} <small>{t("zmiennych: {0}", s.values?.length ?? 0)}</small>{#if s.proposed}<span class="tag">{t("propozycja")}</span>{/if}</summary>
        <div class="set"><SetView id={s.id} editing={opened === s.id} onvariable={(name) => signs.show(name)} /></div>
      </details>
    {:else}<p class="none">{t("Nie ma jeszcze zestawów.{0}", editing ? "" : t(" Dodasz je przez „Edycja” albo na wizualizacji."))}</p>{/each}
    {#if editing}<button type="button" class="tia-btn" onclick={() => (opened = sets.create(t("Nowy zestaw")))}><Icon name="plus" size={12} /> {t("Dodaj zestaw")}</button>{/if}
  </section>

  <section>
    <h2>{t("Rozruch")} <small>{t("przyciski, które „Rozruch linii” naciska po kolei")}</small></h2>
    {#if presses.length}
      <table class="tia-table">
        <thead><tr><th>{t("Przycisk")}</th><th>{t("Zmienna")}</th><th>{t("Po czasie")}</th><th>{t("Trzymany")}</th><th></th></tr></thead>
        <tbody>
          {#each presses as p, at (at)}
            <tr>
              {#if editing}
                <td><input type="text" aria-label={t("Podpis")} value={p.label ?? ""} onchange={(e) => change<PlantPress>("start", presses, at, { ...p, label: e.currentTarget.value })} /></td>
                <td><VarInput single value={p.to} label={t("Zmienna przycisku")} onchange={(to) => change<PlantPress>("start", presses, at, { ...p, to })} /></td>
                <td><input type="number" class="value" min="0" step="100" aria-label={t("Po czasie, ms")} value={p.at} onchange={(e) => change<PlantPress>("start", presses, at, { ...p, at: Math.max(0, Math.round(e.currentTarget.valueAsNumber || 0)) })} /> {t("ms")}</td>
                <td><input type="number" class="value" min="50" step="50" aria-label={t("Trzymany, ms")} value={p.hold} onchange={(e) => change<PlantPress>("start", presses, at, { ...p, hold: Math.max(50, Math.round(e.currentTarget.valueAsNumber || 0)) })} /> {t("ms")}</td>
                <td><button type="button" class="tia-btn" aria-label={t("Usuń {0}", p.to)} onclick={() => change("start", presses, at, null)}>×</button></td>
              {:else}<td>{p.label || p.note || "—"}</td><td><code>{p.to}</code></td><td>{t("{0} ms", p.at)}</td><td>{t("{0} ms", p.hold)}</td><td></td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if !editing}<p class="none">{t("Nie opisano przycisków rozruchu.")}</p>{/if}
    {#if editing}<button type="button" class="tia-btn" onclick={() => change<PlantPress>("start", presses, presses.length, { to: "", at: (presses.at(-1)?.at ?? 0) + 500, hold: 300, label: t("Nowy przycisk") })}><Icon name="plus" size={12} /> {t("Dodaj przycisk")}</button>{/if}
  </section>
{/if}

<style>
  details {
    margin-bottom: 6px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
  }
  summary {
    padding: 7px 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .set {
    max-width: 640px;
    padding: 0 12px 8px;
  }
  .line {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font-size: 11px;
    cursor: pointer;
  }
  section {
    padding: 4px 16px 12px;
    font-size: 12.5px;
  }
  h2 {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: baseline;
    margin: 12px 0 8px;
    font-size: 13.5px;
  }
  h2 small,
  small {
    color: var(--text-muted);
    font-size: 11.5px;
    font-weight: 400;
  }
  h3 {
    margin: 10px 0 6px;
    color: var(--text-muted);
    font-size: 12px;
  }
  label input[type="file"] {
    display: none;
  }
  .none {
    margin: 4px 16px;
    color: var(--text-muted);
    font-size: 12.5px;
  }
  section .none {
    margin: 4px 0;
  }
  blockquote {
    margin: 8px 0;
    padding: 8px 12px;
    border-left: 3px solid var(--accent);
    background: var(--bg-card);
    color: var(--text);
  }
  .doubts {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 8px 16px;
    padding: 8px 12px;
    border-radius: 6px;
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 12.5px;
  }
  .doubts.safety {
    border: 1px solid var(--amber);
  }
  .good,
  .tag {
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--green-soft);
    color: var(--green-text);
    font-size: 11px;
    font-weight: 600;
  }
  .tag {
    margin-left: 6px;
    background: var(--amber-soft);
    color: var(--amber-text);
  }
  .first {
    margin: 0 0 8px;
    padding: 8px 12px;
    border: 1px solid var(--red);
    border-radius: 6px;
    background: var(--red-soft);
  }
  ol {
    display: grid;
    gap: 4px;
    margin: 0 0 8px;
    padding: 0;
    list-style: none;
  }
  ol > li {
    display: flex;
    gap: 10px;
    align-items: baseline;
  }
  ol p {
    margin: 2px 0;
  }
  .lamp {
    flex: 0 0 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--border-strong);
  }
  .yes .lamp {
    background: var(--green);
  }
  .no .lamp {
    background: var(--red);
  }
  .later .lamp {
    background: var(--amber);
  }
  .bad {
    color: var(--red-text);
  }
  .form {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 8px;
    align-items: start;
    margin-bottom: 6px;
  }
  .form label:not(.check),
  .form .cell {
    display: grid;
    flex: 1 1 180px;
    gap: 2px;
    color: var(--text-muted);
    font-size: 11px;
  }
  .form .cell {
    flex-grow: 2;
  }
  .form label.small {
    flex: 0 0 110px;
  }
  .form input:not([type="checkbox"]),
  .form select {
    width: 100%;
  }
  .form > button,
  .form > .check {
    margin-top: 17px;
  }
  .form > .check {
    min-height: 26px;
  }
  .check {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    white-space: nowrap;
  }
  .panel {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 8px;
  }
  .control {
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    padding: 6px 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
  }
  .push {
    padding: 6px 14px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: var(--bg-card-2);
    cursor: pointer;
    touch-action: none;
  }
  .push.on {
    border-color: var(--green);
    background: var(--green-soft);
  }
  .switch {
    position: relative;
    flex: 0 0 38px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: var(--border-strong);
    cursor: pointer;
  }
  .switch i {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    transition: left 0.12s ease;
  }
  .switch.on {
    background: var(--green);
  }
  .switch.on i {
    left: 19px;
  }
  .number {
    white-space: nowrap;
  }
  .group td {
    background: var(--bg-card-2);
    font-weight: 600;
  }
  .off td {
    background: var(--amber-soft);
  }
  .note {
    display: block;
  }
  td input[type="text"] {
    width: 100%;
  }
  td .under {
    margin-top: 3px;
  }
  td input.value {
    width: 90px;
  }
</style>
