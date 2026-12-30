<script lang="ts">
  /** The plant around the simulated CPU: tracks with their carriers, drives and what is linked. */
  import Button from "../../shared/components/Button.svelte";
  import FileButton from "../../shared/components/FileButton.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { api } from "../../shared/ipc/api";
  import { plc } from "../../shared/stores/plc.svelte";
  import { noteImport, unusable } from "../hmi/sceneFiles";
  import { count, DRIVE_STATES, parsePlan, problemText } from "./plant";
  import { s7 } from "./s7.svelte";

  const plan = $derived(s7.plan);
  const picture = $derived(s7.picture);
  let editing = $state<string | null>(null);
  let wrong = $state("");
  let search = $state("");
  let moving = $state<number | null>(null);

  $effect(() => s7.watchPlant());

  const wanted = $derived(search.trim().toLowerCase());
  const tracks = $derived((plan?.tracks ?? []).map((track, i) => ({ track, i })).filter(({ track }) => !wanted || track.name.toLowerCase().includes(wanted)));
  const longest = $derived(Math.max(1, ...(plan?.tracks ?? []).map((track) => track.length)));
  const loads = $derived.by(() => {
    const all = new Map<number, { i: number; at: number }[]>();
    (picture?.carriers ?? []).forEach((c, i) => c && all.set(c[0], [...(all.get(c[0]) ?? []), { i, at: c[1] }]));
    return all;
  });
  const kinds = $derived([...new Set((plan?.carriers ?? []).map((c) => c.kind ?? ""))].sort());
  const WIDTH = 720;
  const x = (at: number) => 8 + (at / longest) * (WIDTH - 16);

  async function read(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = "";
    if (file) await take(await file.text(), file.name);
  }
  async function take(text: string, file = "") {
    const found = parsePlan(text);
    if ("error" in found) return void (wrong = found.error);
    const texts = { plant: JSON.stringify(found.plan), hmi: "" };
    const refused = await unusable(texts);
    if (refused) return void (wrong = refused);
    wrong = "";
    editing = null;
    await s7.setPlan(found.plan);
    if (file) await noteImport(file, texts);
  }
  async function save() {
    const res = await api.saveTextFile(`${plan?.name ?? "instalacja"}.json`, JSON.stringify(plan, null, 2));
    if (!res.ok) plc.problem = t("Nie zapisano: {0}", res.error);
  }
  /** A click on a track takes the chosen carrier there. */
  function place(e: MouseEvent & { currentTarget: SVGSVGElement }, track: number, length: number) {
    if (moving === null) return;
    const box = e.currentTarget.getBoundingClientRect();
    const at = (((e.clientX - box.left) / box.width) * WIDTH - 8) / (WIDTH - 16);
    void s7.carry(moving, track, Math.min(length, Math.max(0, at * longest)));
    moving = null;
  }

  // The same with the keyboard: the track from a list and the place in metres.
  let goal = $state({ track: 0, at: 0 });
  function choose(carrier: number, track: number, at: number) {
    moving = moving === carrier ? null : carrier;
    goal = { track, at: Number(at.toFixed(1)) };
  }
  function carry(e: SubmitEvent) {
    e.preventDefault();
    const length = plan?.tracks?.[goal.track]?.length ?? 0;
    if (moving === null || !Number.isFinite(goal.at)) return;
    void s7.carry(moving, goal.track, Math.min(length, Math.max(0, goal.at)));
    moving = null;
  }
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("Instalacja")}</h1>
    <p>{t("Napędy, czujniki i wózki, które odpowiadają programowi.")} {#if plan}<b>{plan.name}</b>: {count(plan)}.{/if}</p>
  </div>
  <div class="tia-actions">
    <FileButton accept=".json" onchange={read}><Icon name="folder-open" size={16} /> {t("Wczytaj opis…")}</FileButton>
    {#if plan}
      {#if s7.on && plan.start?.length}<Button kind="primary" disabled={s7.status?.state === "fault"} onclick={() => void s7.launch()}><Icon name="play" size={16} /> {t("Rozruch linii")}</Button>{/if}
      <Button onclick={() => (editing = JSON.stringify(plan, null, 2))}><Icon name="edit" size={16} /> {t("Edytuj opis")}</Button>
      <Button onclick={save}><Icon name="download" size={16} /> {t("Zapisz do pliku…")}</Button>
      <Button onclick={() => void s7.setPlan(null)}>{t("Usuń")}</Button>
    {:else}
      <Button onclick={() => (editing = JSON.stringify({ name: "Instalacja", spacing: 1, links: [], drives: [], pulses: [], tracks: [], carriers: [] }, null, 2))}><Icon name="plus" size={16} /> {t("Nowy opis")}</Button>
    {/if}
  </div>
</div>

<p class="none"><b>{t("Model, nie dowód bezpieczeństwa.")}</b> {t("Zachowanie obwodu safety jest tu opisane, a nie sprawdzone na sterowniku.")}</p>
{#if wrong}<p class="wrong" role="alert">{wrong}</p>{/if}
{#if editing !== null}
  <section>
    <textarea aria-label={t("Opis instalacji")} spellcheck="false" bind:value={editing}></textarea>
    <p>
      <Button kind="primary" onclick={() => void take(editing ?? "")}>{t("Zastosuj")}</Button>
      <Button onclick={() => ((editing = null), (wrong = ""))}>{t("Anuluj")}</Button>
    </p>
  </section>
{:else if !plan}
  <p class="none">{t("Ten projekt nie ma jeszcze opisu instalacji. Bez niego wejścia mają tylko wartości, które wpiszesz.")}</p>
{:else}
  {#if !s7.on}<p class="none">{t("Kliknij „Symuluj program” na pasku powyżej, aby instalacja ruszyła.")}</p>{/if}
  {#if s7.problems.length}
    <details class="wrong">
      <summary>{t("{0} elementów opisu nie pasuje do programu i nie działa", s7.problems.length)}</summary>
      <ul>{#each s7.problems as p, i (i)}<li><code>{p.place}</code>: {problemText(p)}: <code>{p.text}</code></li>{/each}</ul>
    </details>
  {/if}
  {#if plan.drives?.length}
    <section>
      <h2>{t("Napędy")}</h2>
      <table class="tia-table">
        <thead><tr><th>{t("Napęd")}</th><th>{t("Stan")}</th><th>{t("Prędkość")}</th><th>{t("Zadana")}</th><th>{t("Tor")}</th><th>{t("STW1")}</th><th>{t("ZSW1")}</th><th></th></tr></thead>
        <tbody>
          {#each plan.drives as d, i (d.name)}
            {@const m = picture?.drives[i]}
            <tr class:run={m?.state === "running"} class:bad={m?.state === "fault"}>
              <td><b>{d.name}</b></td>
              <td>{m ? DRIVE_STATES()[m.state] : "—"}</td>
              <td>
                {#if m}<span class="speed"><i style:width="{Math.min(100, (Math.abs(m.speed) / (d.highest ?? 1500)) * 100)}%"></i></span> {t("{0} obr./min", Math.round(m.speed))}{/if}
              </td>
              <td>{m ? Math.round(m.setpoint) : ""}</td>
              <td>{m ? `${m.metres.toFixed(2)} m/s` : ""}</td>
              <td><code>{m ? m.control.toString(16).toUpperCase().padStart(4, "0") : ""}</code></td>
              <td><code>{m ? m.status.toString(16).toUpperCase().padStart(4, "0") : ""}</code></td>
              <td>{#if m}<Button onclick={() => void s7.trip(i, m.state !== "fault")}>{m.state === "fault" ? t("Usuń przyczynę") : t("Wywołaj usterkę")}</Button>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
  {#if plan.tracks?.length}
    <section>
      <h2>{t("Tory")} <input type="search" placeholder={t("Filtruj tory…")} aria-label={t("Filtruj tory")} bind:value={search} /></h2>
      {#if moving !== null}<p class="none">{t("Kliknij miejsce na torze, na które ma trafić wózek {0}.", plan.carriers?.[moving]?.name)}</p>
        <form class="carry" onsubmit={carry}>
          <label>{t("Tor")} <select bind:value={goal.track}>{#each plan.tracks as one, i (one.name)}<option value={i}>{one.name}</option>{/each}</select></label>
          <label>{t("Miejsce [m]")} <input type="number" step="0.1" min="0" max={plan.tracks[goal.track]?.length} bind:value={goal.at} /></label>
          <Button type="submit" kind="primary">{t("Przestaw")}</Button>
          <Button onclick={() => (moving = null)}>{t("Anuluj")}</Button>
        </form>{/if}
      {#each tracks as { track, i } (track.name)}
        <div class="track">
          <span title={track.drive}>{track.name}</span>
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <svg viewBox="0 0 {WIDTH} 30" role="group" aria-label={t("Tor {0}", track.name)} onclick={(e) => place(e, i, track.length)}>
            <path class="rail" d="M8 20H{x(track.length)}" />
            {#each track.sensors ?? [] as s, n (n)}<rect class="sensor" x={x(s.from)} y="22" width={Math.max(3, x(s.until) - x(s.from))} height="5"><title>{s.to}</title></rect>{/each}
            {#each track.stops ?? [] as s, n (n)}<path class="stop" class:open={picture?.stops[i]?.[n]} d="M{x(s.at)} 8V20"><title>{s.open}</title></path>{/each}
            {#each loads.get(i) ?? [] as c (c.i)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <circle class="carrier" class:second={kinds.indexOf(plan.carriers?.[c.i]?.kind ?? "") > 0} class:chosen={moving === c.i} cx={x(c.at)} cy="15" r="6" role="button" tabindex="0" aria-pressed={moving === c.i} aria-label={t("Wózek {0}, tor {1}, {2} m", plan.carriers?.[c.i]?.name, track.name, c.at.toFixed(1))} onkeydown={(e) => { if (e.key !== "Enter" && e.key !== " ") return; e.preventDefault(); choose(c.i, i, c.at); }} onclick={(e) => (e.stopPropagation(), choose(c.i, i, c.at))}><title>{plan.carriers?.[c.i]?.name} {t("{0}: {1} m; kliknij, aby przestawić", plan.carriers?.[c.i]?.kind ?? "", c.at.toFixed(1))}</title></circle>
            {/each}
          </svg>
          <small>{(track.exits ?? []).map((e) => e.to).join(", ")}</small>
        </div>
      {/each}
    </section>
  {/if}
{/if}

<style>
  section {
    padding: 4px 16px 12px;
    font-size: 14px;
  }
  h2 {
    display: flex;
    gap: 12px;
    align-items: center;
    margin: 12px 0 8px;
    font-size: 14px;
  }
  .carry {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 12px;
    align-items: center;
    margin: 4px 16px 12px;
  }
  textarea {
    width: 100%;
    height: 60vh;
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .none {
    margin: 4px 16px;
    color: var(--text-muted);
  }
  .wrong {
    margin: 8px 16px;
    padding: 8px 12px;
    border: 1px solid var(--amber);
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 14px;
  }
  .run td {
    background: var(--green-soft);
  }
  .bad td {
    background: var(--red-soft);
  }
  .speed {
    display: inline-block;
    width: 80px;
    height: 7px;
    background: var(--bg-hover);
    overflow: hidden;
  }
  .speed i {
    display: block;
    height: 100%;
    background: var(--green);
  }
  .track {
    display: grid;
    grid-template-columns: 190px minmax(300px, 1fr) 160px;
    gap: 10px;
    align-items: center;
    font-size: 14px;
  }
  .track span {
    font-weight: 600;
    text-align: right;
    overflow-wrap: anywhere;
  }
  .track small {
    color: var(--text-muted);
  }
  svg {
    width: 100%;
  }
  .rail {
    stroke: var(--border-strong);
    stroke-width: 3;
  }
  .sensor {
    fill: var(--accent);
    opacity: 0.55;
  }
  .stop {
    stroke: var(--red);
    stroke-width: 4;
  }
  .stop.open {
    stroke: var(--green);
    stroke-dasharray: 3 3;
  }
  .carrier {
    fill: var(--amber);
    stroke: var(--text);
    cursor: pointer;
  }
  .carrier.second {
    fill: var(--purple);
  }
  .carrier.chosen {
    fill: var(--accent);
    stroke-width: 2.5;
  }
</style>
