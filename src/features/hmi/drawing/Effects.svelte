<script lang="ts">
  /** Which contacts of the safety circuit stop which drives, tried out on a copy of the CPU. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { s7 } from "../../sim7/s7.svelte";
  import type { S7Effect } from "../../../shared/types/s7";
  import { judged, plain } from "../signals";
  import { signs } from "./signs.svelte";

  const drives = $derived((s7.plan?.drives ?? []).map((d) => d.name));
  const titleOf = (s: S7Effect) => s.label || plain(s.name);

  /** What to say about the torque of these drives at the time of the trial. */
  const doubts = $derived.by(() => {
    const { effects } = signs;
    if (!effects) return [];
    return [
      effects.dead.length ? t("Już przed próbą bez momentu: {0}. Dla nich wynik nic nie mówi.", effects.dead.join(", ")) : "",
      effects.unknown.length ? t("Bez bitu STO w opisie: {0}.", effects.unknown.join(", ")) : "",
      effects.assumed ? t("Obwód safety odtwarza {0} powiązań z opisu instalacji, a nie program sterownika.", effects.assumed) : "",
      effects.cut ? t("Próbę przerwano po minucie, brakuje części styków.") : "",
    ].filter(Boolean);
  });

  // -- the exercise --------------------------------------------------------------------
  let task = $state.raw<S7Effect | null>(null);
  let guess = $state.raw(new Set<string>());
  let told = $state(false);
  function ask() {
    const all = (signs.effects?.sources ?? []).filter((s) => s !== task);
    task = all[Math.floor(Math.random() * all.length)] ?? null;
    guess = new Set();
    told = false;
    signs.picked = null;
  }
  function tick(name: string) {
    const next = new Set(guess);
    if (!next.delete(name)) next.add(name);
    guess = next;
  }
  function check() {
    if (!task) return;
    told = true;
    signs.picked = { title: titleOf(task), drives: task.drives, contacts: [task.name] };
  }
  const result = $derived(task && told ? judged(guess, task.drives) : null);
</script>

<section>
  <h3>{t("Strefy i skutki")}</h3>
  {#if !signs.effects}
    <p>{t("Symulator otworzy po kolei każdy styk obwodu safety na kopii sterownika i sprawdzi, które napędy tracą moment. Praca linii się nie zmienia.")}</p>
    <button type="button" class="tia-btn" disabled={!s7.on || signs.counting} onclick={() => void signs.countEffects()}>{signs.counting ? t("Liczenie…") : t("Policz skutki")}</button>
    {#if !s7.on}<p>{t("Najpierw kliknij „Symuluj program”.")}</p>{/if}
  {:else}
    {#if signs.zones.length}
      <ul>
        {#each signs.zones as z, n (z.drives.join())}
          {@const title = t("Strefa {0}: styki {1}, napędy {2}", n + 1, z.sources.length, z.drives.length)}
          <li><button type="button" class="link" class:active={signs.picked?.title === title} onclick={() => (signs.picked = signs.picked?.title === title ? null : { title, drives: z.drives, contacts: z.sources.map((s) => s.name) })}>{title}</button><small>{z.drives.join(", ")}</small></li>
        {/each}
      </ul>
    {:else}<p>{t("Żaden styk nie odłączył momentu żadnego napędu.")}</p>{/if}
    {#each doubts as d (d)}<p class="doubt">{d}</p>{/each}
    <p>{t("Stan z chwili próby: {0}.", signs.effectsAt || t("nieznany"))} <button type="button" class="link" disabled={!s7.on || signs.counting} onclick={() => void signs.countEffects()}>{signs.counting ? t("Liczenie…") : t("Policz ponownie")}</button></p>

    <h4>{t("Ćwiczenie: przewidź, co stanie")}</h4>
    {#if !task}
      <button type="button" class="tia-btn" disabled={!signs.effects.sources.length} onclick={ask}>{t("Zacznij")}</button>
    {:else}
      <p><b>{titleOf(task)}</b> {t("zmienia się na {0}. Które napędy tracą moment?", task.value)}</p>
      <div class="drives">
        {#each drives as name (name)}
          <label class:hit={result?.hit.includes(name)} class:missed={result?.missed.includes(name)} class:extra={result?.extra.includes(name)}><input type="checkbox" checked={guess.has(name)} disabled={told} onchange={() => tick(name)} /> {name}{result?.missed.includes(name) ? t(" (pominięty)") : result?.extra.includes(name) ? t(" (nie staje)") : ""}</label>
        {/each}
      </div>
      {#if result}
        <p role="status"><b>{result.missed.length || result.extra.length ? t("Trafione: {0} z {1}, niepotrzebnie zaznaczone: {2}.", result.hit.length, task.drives.length, result.extra.length) : task.drives.length ? t("Wszystko się zgadza.") : t("Zgadza się: żaden napęd nie traci momentu.")}</b></p>
        <button type="button" class="tia-btn" onclick={ask}>{t("Następne")}</button>
      {:else}<button type="button" class="tia-btn" onclick={check}>{t("Sprawdź")}</button>{/if}
      <button type="button" class="tia-btn" onclick={() => ((task = null), (signs.picked = null))}>{t("Zakończ")}</button>
    {/if}
  {/if}
</section>

<style>
  h3 {
    margin: 0 0 6px;
    font-size: 13px;
  }
  h4 {
    margin: 12px 0 4px;
    font-size: 12px;
  }
  section {
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  p {
    margin: 4px 0;
    color: var(--text-muted);
    line-height: 1.45;
  }
  .doubt {
    color: var(--amber-text);
  }
  ul {
    margin: 4px 0;
    padding: 0;
    list-style: none;
  }
  li {
    margin: 4px 0;
  }
  small {
    display: block;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .link:hover,
  .link.active {
    text-decoration: underline;
  }
  .link.active {
    font-weight: 700;
  }
  .drives {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px 8px;
    margin: 6px 0;
  }
  .hit {
    font-weight: 700;
  }
  .missed,
  .extra {
    color: var(--red-text);
  }
</style>
