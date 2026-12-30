<script lang="ts">
  /**
   * Time chart of the watched signals, one lane for each on a shared time axis.
   * The names beside the lanes also show the values under the cursor and how
   * long a level lasted, so no legend or floating box is needed.
   */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { say } from "../../shared/stores/announce.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { parseVarString } from "../../shared/ladder/address/addressFormat";
  import { symbolAt, timeText } from "../../shared/ladder/elementFields";
  import { isBitAddress } from "../../shared/ladder/simulation";
  import { MAX_SIGNALS, trend } from "./trend.svelte";
  import { lastEdges, nextEdge, spanAt, stepPath, tickStep, valueAt, valueRange } from "./trendChart";

  /** Addresses of the open table. */
  let { watched }: { watched: string[] } = $props();

  const SPANS = [2, 5, 10, 30, 60];
  const PAD = 5;
  const AXIS = 20;

  let seconds = $state(10);
  /** End of the view while it stands still, in ms; `null` follows the PLC. */
  let frozen = $state<number | null>(null);
  /** Newest sample when it was stopped: the marks count from it. */
  let zero = $state(0);
  let cursor = $state<number | null>(null);
  let width = $state(0);
  let picking = $state(false);

  onMount(() => trend.view());

  const samples = $derived(trend.samples);
  const newest = $derived(samples.ms.at(-1) ?? 0);
  const t1 = $derived(frozen ?? newest);
  const t0 = $derived(t1 - seconds * 1000);
  const origin = $derived(frozen === null ? newest : zero);

  const lanes = $derived.by(() => {
    let top = 0;
    return trend.signals.map((address, row) => {
      const at = parseVarString(address)!;
      const bit = isBitAddress(at.address) || at.prefix === "T" || at.prefix === "C";
      const height = bit ? 30 : 46;
      const lane = { address, row, bit, top, height, time: at.prefix === "TV", name: symbolAt(plc.symbols, at.address)?.name ?? "" };
      top += height;
      return lane;
    });
  });
  const height = $derived(lanes.reduce((sum, l) => sum + l.height, 0));
  const bits = $derived(lanes.filter((l) => l.bit).map((l) => l.row));

  const drawn = $derived(
    lanes.map((lane) => {
      const range = lane.bit ? ([0, 1] as [number, number]) : valueRange(samples, lane.row, t0, t1);
      const [low, high] = range ?? [0, 0];
      const [top, floor] = [lane.top + PAD, lane.top + lane.height - PAD];
      const y = (v: number) => (high === low ? (top + floor) / 2 : floor - ((v - low) / (high - low)) * (floor - top));
      return { lane, range, ...stepPath(samples, lane.row, { t0, t1, width }, y, floor) };
    }),
  );
  const ticks = $derived.by(() => {
    const step = tickStep(t1 - t0);
    const out: { x: number; text: string }[] = [];
    for (let time = origin - Math.floor((origin - t0) / step) * step; time <= t1; time += step) {
      out.push({ x: ((time - t0) / (t1 - t0)) * width, text: ago(time) });
    }
    return out;
  });
  const edges = $derived(lastEdges(samples, bits, 30));

  function ago(time: number): string {
    const s = (time - origin) / 1000;
    return s === 0 ? "0 s" : `${s < 0 ? "−" : "+"}${Number(Math.abs(s).toFixed(3))} s`;
  }
  const show = (value: number | null, time: boolean) => (value === null ? "—" : time ? timeText(value) : String(value));

  function lasted(row: number, time: number): string {
    const span = spanAt(samples, row, time);
    return span ? `${span.open ? "≥ " : ""}${timeText(span.to - span.from)}` : "";
  }

  function freeze(at = newest) {
    if (frozen === null) zero = newest;
    frozen = Math.max(Math.min(at, zero), Math.min(zero, (samples.ms[0] ?? 0) + seconds * 1000));
  }
  function run() {
    frozen = null;
    cursor = null;
  }

  // ── Pointer: it moves the cursor, and dragging moves the time ──────────────

  let grab: { x: number; end: number } | null = null;
  const timeAt = (e: PointerEvent) => {
    const box = (e.currentTarget as Element).getBoundingClientRect();
    return t0 + ((e.clientX - box.left) / box.width) * (t1 - t0);
  };
  function onMove(e: PointerEvent) {
    if (grab) {
      const box = (e.currentTarget as Element).getBoundingClientRect();
      const moved = e.clientX - grab.x;
      if (frozen === null && Math.abs(moved) < 4) return;
      freeze(grab.end - (moved / box.width) * (t1 - t0));
    }
    cursor = timeAt(e);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      const step = e.key === "ArrowLeft" ? -1 : 1;
      const to = nextEdge(samples, bits, cursor ?? t1 + 1, step);
      if (to !== null) {
        if (to < t0 || to > t1) freeze(to + seconds * 500);
        else freeze(t1);
        cursor = to;
        // The values stand beside the names, where a reader does not look.
        say([ago(Math.round(to)), ...lanes.map((l) => `${l.name || l.address} ${show(valueAt(samples, l.row, to), l.time)}`)].join(", "));
      }
    } else if (e.key === "Escape" && (cursor !== null || frozen !== null)) run();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  const choices = $derived([...new Set([...trend.signals, ...watched])]);
  function pick(address: string, on: boolean) {
    if (on) trend.set([...trend.signals, address]);
    else trend.remove(address);
  }
</script>

<section class="trend" aria-label={t("Wykres sygnałów w czasie")}>
  <div class="bar">
    <div class="spans" role="group" aria-label={t("Ile czasu widać")}>
      {#each SPANS as s (s)}
        <button type="button" class:active={seconds === s} aria-pressed={seconds === s} onclick={() => (seconds = s)}>{s} s</button>
      {/each}
    </div>
    <Button disabled={!samples.ms.length} onclick={() => (frozen === null ? freeze() : run())}>
      {frozen === null ? t("Zatrzymaj") : t("Na żywo")}
    </Button>
    <Button aria-expanded={picking} onclick={() => (picking = !picking)}>
      {t("Sygnały ({0})", trend.signals.length)}
    </Button>
  </div>

  {#if picking}
    <div class="picks">
      {#each choices as a (a)}
        {@const on = trend.signals.includes(a)}
        <label>
          <input
            type="checkbox"
            checked={on}
            disabled={!on && trend.signals.length >= MAX_SIGNALS}
            onchange={(e) => pick(a, e.currentTarget.checked)}
          />
          <code>{a}</code>
          {symbolAt(plc.symbols, parseVarString(a)!.address)?.name ?? ""}
        </label>
      {:else}
        <span class="muted">{t("Ta tabela jest pusta. Dodaj do niej zmienne.")}</span>
      {/each}
    </div>
  {/if}

  {#if trend.error}<p class="error" role="alert">{trend.error}</p>{/if}

  {#if lanes.length === 0}
    <p class="muted">{t("Wybierz sygnały powyżej albo wskaż element w drabince i użyj „Pokaż na wykresie”.")}</p>
  {:else}
    <div class="scroll">
      <div class="names">
        {#each lanes as lane (lane.address)}
          {@const time = cursor ?? t1}
          {@const range = drawn[lane.row]?.range}
          <div class="name" style="height:{lane.height}px">
            <span class="who" title={[lane.address, lane.name].filter(Boolean).join(" ")}>
              <code>{lane.address}</code> {lane.name}
            </span>
            <span class="now">
              <strong>{show(valueAt(samples, lane.row, time), lane.time)}</strong>
              {#if cursor !== null && lane.bit}
                <small>{lasted(lane.row, cursor)}</small>
              {:else if !lane.bit && range}
                <small>{show(range[0], lane.time)} – {show(range[1], lane.time)}</small>
              {/if}
            </span>
            <button type="button" class="off" title={t("Zdejmij z wykresu")} aria-label={t("Zdejmij {0} z wykresu", lane.address)} onclick={() => trend.remove(lane.address)}
              ><Icon name="x" size={12} /></button
            >
          </div>
        {/each}
        <div class="when" style="height:{AXIS}px">{cursor === null ? "" : ago(Math.round(cursor))}</div>
      </div>
      <div class="plot" bind:clientWidth={width}>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (arrows go from change to change) -->
        <svg
          {width}
          height={height + AXIS}
          tabindex="0"
          role="group"
          aria-label={t("Przebiegi. Strzałki w lewo i w prawo przechodzą do kolejnych zmian, a wartości są przy nazwach.")}
          onpointerdown={(e) => {
            if (e.button !== 0) return;
            grab = { x: e.clientX, end: t1 };
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onpointermove={onMove}
          onpointerup={() => (grab = null)}
          onpointercancel={() => (grab = null)}
          onpointerleave={() => {
            if (!grab) cursor = null;
          }}
          onkeydown={onKey}
        >
          {#each ticks as tick (tick.text)}
            <line class="grid" x1={tick.x} x2={tick.x} y1="0" y2={height} />
            <text x={tick.x} y={height + 14} text-anchor={tick.x < 24 ? "start" : tick.x > width - 24 ? "end" : "middle"}>{tick.text}</text>
          {/each}
          {#each drawn as d (d.lane.address)}
            <line class="grid" x1="0" x2={width} y1={d.lane.top + d.lane.height - 0.5} y2={d.lane.top + d.lane.height - 0.5} />
            <path class="area" d={d.area} />
            <path class="line" d={d.line} />
          {/each}
          {#if cursor !== null}
            {@const x = ((cursor - t0) / (t1 - t0)) * width}
            <line class="cursor" x1={x} x2={x} y1="0" y2={height} />
          {/if}
        </svg>
        {#if !samples.ms.length}
          <p class="none">{plc.status?.run_state === "run" ? t("Zbieram próbki…") : t("Naciśnij Start PLC, aby zobaczyć przebiegi.")}</p>
        {/if}
      </div>
    </div>
    {#if edges.length}
      <details>
        <summary>{t("Lista zmian")}</summary>
        <table>
          <thead><tr><th>{t("Czas")}</th><th>{t("Sygnał")}</th><th>{t("Nowa wartość")}</th><th>{t("Trwała")}</th></tr></thead>
          <tbody>
            {#each edges as edge (`${edge.t}:${edge.row}`)}
              <tr>
                <td>{ago(edge.t)}</td>
                <td><code>{trend.signals[edge.row]}</code> {lanes[edge.row]?.name ?? ""}</td>
                <td>{edge.value}</td>
                <td>{lasted(edge.row, edge.t)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </details>
    {/if}
  {/if}
</section>

<style>
  .trend {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 60%;
    padding: 8px 10px;
    overflow: auto;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text);
    font-size: 14px;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .spans {
    display: inline-flex;
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .spans button {
    padding: 3px 8px;
    border: 0;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .spans button.active {
    background: var(--accent);
    color: var(--accent-contrast);
  }
  .picks {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    padding: 6px 8px;
    max-height: 120px;
    overflow: auto;
    border: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }
  .picks label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  code {
    font-family: var(--font-mono);
    font-weight: 600;
  }
  p {
    margin: 0;
  }
  .muted {
    color: var(--text-muted);
  }
  .error {
    color: var(--red-text);
    font-weight: 600;
  }
  .scroll {
    display: flex;
    flex-shrink: 0;
  }
  .names {
    flex: 0 0 128px;
    min-width: 0;
  }
  .name {
    position: relative;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding-right: 8px;
    border-bottom: 1px solid var(--border-subtle);
    line-height: 13px;
  }
  .who,
  .now {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who {
    font-size: 14px;
  }
  .now {
    font-variant-numeric: tabular-nums;
  }
  .now strong {
    color: var(--text-strong);
  }
  .now small {
    margin-left: 4px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .off {
    position: absolute;
    top: 2px;
    right: 4px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    background: var(--bg-card);
    color: var(--text-muted);
    opacity: 0;
    cursor: pointer;
  }
  .name:hover .off,
  .off:focus-visible {
    opacity: 1;
  }
  .when {
    padding-top: 3px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }
  .plot {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  svg {
    display: block;
    touch-action: none;
    cursor: crosshair;
  }
  svg:focus-visible {
    outline: 2px solid var(--accent);
  }
  .grid {
    stroke: var(--border-subtle);
  }
  text {
    fill: var(--text-muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .area {
    fill: var(--accent);
    opacity: 0.1;
  }
  .cursor {
    stroke: var(--text-muted);
  }
  .none {
    position: absolute;
    inset: 0 0 20px;
    display: grid;
    place-items: center;
    text-align: center;
    color: var(--text-muted);
    pointer-events: none;
  }
  table {
    margin-top: 4px;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 2px 16px 2px 0;
    text-align: left;
  }
  th {
    color: var(--text-muted);
    font-weight: 600;
  }
  summary {
    cursor: pointer;
    color: var(--text-muted);
  }
</style>
