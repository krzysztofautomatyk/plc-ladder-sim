<script lang="ts">
  /** Records variables scan by scan around a moment, as a trace of TIA Portal does. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import VarInput from "../hmi/editor/VarInput.svelte";
  import { recorder } from "./recorder.svelte";
  import { lineOf, MOST_NAMES, planWrong } from "./recording";
  import { s7 } from "./s7.svelte";

  const plan = $derived(recorder.plan);
  const wrong = $derived(planWrong(plan));
  const now = $derived(recorder.now);
  $effect(() => {
    // Asked again when a recording begins and when another program was loaded.
    void [recorder.busy, s7.status?.mirror];
    if (s7.on) return recorder.watch();
  });
  const PHASES = $derived({ waiting: t("Czeka na wyzwalacz"), recording: t("Nagrywa"), done: t("Gotowe"), broken: t("Nagranie przerwane") });
  const HEIGHT = 56;
  let width = $state(600);
  /** The sample under the pointer. */
  let at = $state<number | null>(null);
  const samples = $derived(now?.samples ?? []);
  const span = $derived(samples.length ? Math.max(1, samples.at(-1)![0] - samples[0]![0]) : 1);
  const zero = $derived(now?.triggerMs ?? samples[0]?.[0] ?? 0);
  const x = (ms: number) => (samples.length ? ((ms - samples[0]![0]) / span) * width : 0);
  const chosen = $derived(at === null ? null : samples[Math.min(at, samples.length - 1)]);
  const number = (v: number | null | undefined) => (v === null || v === undefined ? "—" : String(Number(v.toPrecision(7))));
  function point(e: PointerEvent & { currentTarget: SVGElement }) {
    const box = e.currentTarget.getBoundingClientRect();
    const ms = samples[0]![0] + ((e.clientX - box.left) / Math.max(1, box.width)) * span;
    let best = 0;
    samples.forEach(([one], i) => {
      if (Math.abs(one - ms) < Math.abs(samples[best]![0] - ms)) best = i;
    });
    at = best;
  }
  const names = (row: number, name: string | null) => recorder.change({ names: name === null ? plan.names.filter((_, i) => i !== row) : plan.names.map((n, i) => (i === row ? name : n)) });
  const whole = (e: Event & { currentTarget: HTMLInputElement }, least: number) => Math.min(10_000, Math.max(least, Math.round(e.currentTarget.valueAsNumber || 0)));
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("Nagranie przebiegów")}</h1>
    <p>{t("Zapisuje zmienne cykl po cyklu wokół wybranej chwili, więc widać także impuls trwający jeden cykl.")}</p>
  </div>
  <div class="tia-actions">
    {#if recorder.busy}<Button onclick={() => void recorder.stop()}><Icon name="stop" size={16} /> {t("Zakończ")}</Button>
    {:else}<Button kind="primary" disabled={!s7.on || !!wrong} title={s7.on ? wrong : t("Najpierw uruchom symulację programu")} onclick={() => void recorder.start()}><Icon name="play" size={16} /> {t("Nagrywaj")}</Button>{/if}
    <Button disabled={!samples.length} title={t("Plik CSV w folderze Pobrane")} onclick={() => void recorder.save()}><Icon name="download" size={16} /> {t("Zapisz nagranie")}</Button>
  </div>
</div>

<div class="page">
  <fieldset disabled={recorder.busy}>
    <section>
      <h2>{t("Zmienne")}</h2>
      {#each plan.names as name, row (row)}
        <div class="line"><VarInput single value={name} label={t("Zmienna")} onchange={(to) => names(row, to)} /><Button aria-label={t("Usuń {0}", name)} onclick={() => names(row, null)}>×</Button></div>
      {/each}
      <div class="line">
        <Button disabled={plan.names.length >= MOST_NAMES} onclick={() => recorder.change({ names: [...plan.names, ""] })}><Icon name="plus" size={12} /> {t("Dodaj zmienną")}</Button>
        {#if s7.list.length}<Button onclick={() => recorder.change({ names: [...new Set([...plan.names.filter(Boolean), ...s7.list])].slice(0, MOST_NAMES) })}>{t("Weź z Watch")}</Button>{/if}
      </div>
    </section>
    <section>
      <h2>{t("Wyzwalacz")}</h2>
      <div class="who">
        <VarInput single value={plan.trigger.name} label={t("Zmienna wyzwalacza")} placeholder={t("brak: od razu")} onchange={(name) => recorder.change({ trigger: { ...plan.trigger, name } })} />
      </div>
      <div class="line">
        <select aria-label={t("Kierunek")} value={plan.trigger.rising ? "up" : "down"} onchange={(e) => recorder.change({ trigger: { ...plan.trigger, rising: e.currentTarget.value === "up" } })}>
          <option value="up">{t("osiąga albo przekracza")}</option><option value="down">{t("spada poniżej")}</option>
        </select>
        <input type="text" class="short" aria-label={t("Próg")} value={plan.trigger.level} onchange={(e) => recorder.change({ trigger: { ...plan.trigger, level: e.currentTarget.value } })} />
      </div>
      <div class="line">
        <label>{t("Co ile cykli")} <input type="number" class="short" min="1" value={plan.every} onchange={(e) => recorder.change({ every: whole(e, 1) })} /></label>
        <label>{t("Próbek przed")} <input type="number" class="short" min="0" disabled={!plan.trigger.name} value={plan.before} onchange={(e) => recorder.change({ before: whole(e, 0) })} /></label>
        <label>{t("Próbek od wyzwolenia")} <input type="number" class="short" min="1" value={plan.after} onchange={(e) => recorder.change({ after: whole(e, 1) })} /></label>
      </div>
    </section>
  </fieldset>

  {#if now}
    <p role="status"><strong>{PHASES[now.phase]}</strong> · {t("Próbki: {0}", now.taken)}{#if now.phase === "broken"} · {t("Program zaczął od nowa, zmienił się albo zakończono nagrywanie.")}{/if}{#if recorder.busy && !s7.running} · {t("Sterownik stoi, więc nic się nie nagrywa.")}{/if}</p>
  {/if}
  {#if samples.length > 1}
    <div class="chart">
      {#each now!.names as name, row (name)}
        {@const line = lineOf(now!, row, width, HEIGHT)}
        <div class="lane">
          <div class="name"><code title={name}>{name}</code><b>{number(chosen?.[1][row])}</b><small>{t("od {0} do {1}", number(line.low), number(line.high))}</small></div>
          <div class="plot" bind:clientWidth={width}>
            <svg viewBox="0 0 {width} {HEIGHT}" height={HEIGHT} role="img" aria-label={t("{0}: od {1} do {2}", name, number(line.low), number(line.high))} onpointermove={point}>
              {#if now!.triggerMs !== null}<line class="trigger" x1={x(now!.triggerMs)} x2={x(now!.triggerMs)} y1="0" y2={HEIGHT} />{/if}
              {#if chosen}<line class="cursor" x1={x(chosen[0])} x2={x(chosen[0])} y1="0" y2={HEIGHT} />{/if}
              <path d={line.path} />
            </svg>
          </div>
        </div>
      {/each}
      <label class="time">{t("Chwila: {0} ms od wyzwolenia", chosen ? chosen[0] - zero : 0)} <input type="range" min="0" max={samples.length - 1} value={at ?? 0} oninput={(e) => (at = e.currentTarget.valueAsNumber)} /></label>
    </div>
  {/if}
</div>

<style>
  .page {
    display: grid;
    gap: 12px;
    padding: 12px 16px;
    font-size: 14px;
  }
  fieldset {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 12px 24px;
    margin: 0;
    padding: 0;
    border: 0;
  }
  h2 {
    margin: 0 0 6px;
    font-size: 14px;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin-bottom: 6px;
  }
  .who {
    display: grid;
    margin-bottom: 6px;
  }
  .short {
    width: 80px;
  }
  p {
    margin: 0;
  }
  .lane {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: 10px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .name {
    display: grid;
    align-content: center;
    min-width: 0;
  }
  .name code {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name b {
    font-family: var(--font-mono);
  }
  small {
    color: var(--text-muted);
    font-size: 12px;
  }
  svg {
    display: block;
    width: 100%;
    background: var(--bg-card);
  }
  path {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
  }
  .trigger {
    stroke: var(--red);
    stroke-dasharray: 4 3;
  }
  .cursor {
    stroke: var(--text-muted);
  }
  .time {
    display: grid;
    gap: 4px;
    margin: 8px 0 0 210px;
  }
</style>
