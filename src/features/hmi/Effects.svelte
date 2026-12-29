<script lang="ts">
  /** Which contacts of the safety circuit stop which drives, tried out on a copy of the CPU. */
  import { s7 } from "../sim7/s7.svelte";
  import type { S7Effect } from "../sim7/types";
  import { judged, plain } from "./signals";
  import { signs } from "./signs.svelte";

  const drives = $derived((s7.plan?.drives ?? []).map((d) => d.name));
  const titleOf = (s: S7Effect) => s.label || plain(s.name);

  /** What to say about the torque of these drives at the time of the trial. */
  const doubts = $derived.by(() => {
    const { effects } = signs;
    if (!effects) return [];
    return [
      effects.dead.length ? `Już przed próbą bez momentu: ${effects.dead.join(", ")}. Dla nich wynik nic nie mówi.` : "",
      effects.unknown.length ? `Bez bitu STO w opisie: ${effects.unknown.join(", ")}.` : "",
      effects.assumed ? `Obwód safety odtwarza ${effects.assumed} powiązań z opisu instalacji, a nie program sterownika.` : "",
      effects.cut ? "Próbę przerwano po minucie, brakuje części styków." : "",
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
  <h3>Strefy i skutki</h3>
  {#if !signs.effects}
    <p>Symulator otworzy po kolei każdy styk obwodu safety na kopii sterownika i sprawdzi, które napędy tracą moment. Praca linii się nie zmienia.</p>
    <button type="button" class="tia-btn" disabled={!s7.on || signs.counting} onclick={() => void signs.countEffects()}>{signs.counting ? "Liczenie…" : "Policz skutki"}</button>
    {#if !s7.on}<p>Najpierw kliknij „Symuluj program”.</p>{/if}
  {:else}
    {#if signs.zones.length}
      <ul>
        {#each signs.zones as z, n (z.drives.join())}
          {@const title = `Strefa ${n + 1}: styki ${z.sources.length}, napędy ${z.drives.length}`}
          <li><button type="button" class="link" class:active={signs.picked?.title === title} onclick={() => (signs.picked = signs.picked?.title === title ? null : { title, drives: z.drives, contacts: z.sources.map((s) => s.name) })}>{title}</button><small>{z.drives.join(", ")}</small></li>
        {/each}
      </ul>
    {:else}<p>Żaden styk nie odłączył momentu żadnego napędu.</p>{/if}
    {#each doubts as d (d)}<p class="doubt">{d}</p>{/each}
    <p>Stan z chwili próby: {signs.effectsAt || "nieznany"}. <button type="button" class="link" disabled={!s7.on || signs.counting} onclick={() => void signs.countEffects()}>{signs.counting ? "Liczenie…" : "Policz ponownie"}</button></p>

    <h4>Ćwiczenie: przewidź, co stanie</h4>
    {#if !task}
      <button type="button" class="tia-btn" disabled={!signs.effects.sources.length} onclick={ask}>Zacznij</button>
    {:else}
      <p><b>{titleOf(task)}</b> zmienia się na {task.value}. Które napędy tracą moment?</p>
      <div class="drives">
        {#each drives as name (name)}
          <label class:hit={result?.hit.includes(name)} class:missed={result?.missed.includes(name)} class:extra={result?.extra.includes(name)}><input type="checkbox" checked={guess.has(name)} disabled={told} onchange={() => tick(name)} /> {name}{result?.missed.includes(name) ? " (pominięty)" : result?.extra.includes(name) ? " (nie staje)" : ""}</label>
        {/each}
      </div>
      {#if result}
        <p role="status"><b>{result.missed.length || result.extra.length ? `Trafione: ${result.hit.length} z ${task.drives.length}, niepotrzebnie zaznaczone: ${result.extra.length}.` : task.drives.length ? "Wszystko się zgadza." : "Zgadza się: żaden napęd nie traci momentu."}</b></p>
        <button type="button" class="tia-btn" onclick={ask}>Następne</button>
      {:else}<button type="button" class="tia-btn" onclick={check}>Sprawdź</button>{/if}
      <button type="button" class="tia-btn" onclick={() => ((task = null), (signs.picked = null))}>Zakończ</button>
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
