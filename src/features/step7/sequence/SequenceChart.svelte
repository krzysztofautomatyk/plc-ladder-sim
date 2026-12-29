<script lang="ts">
  /** A sequence as a chart: steps with their actions, transitions with their conditions, branches and jumps. */
  import { t } from "../../../shared/i18n/index.svelte";
  import type { MirrorSequence } from "../../../shared/types/mirror";
  import { drag, type Load } from "../desk/drag.svelte";
  import { isStep } from "./chain";
  import { BOX, draw } from "./draw";

  export interface Goal {
    at: string;
    to?: string;
  }
  let { sequence, chosen = new Set(), stands, wrong = new Set(), zoom = 1, choose, edit, menu, takes, drop }: {
    sequence: MirrorSequence;
    chosen?: ReadonlySet<string>;
    /** Whether a step is active in the simulated CPU, by its name. */
    stands?: (name: string) => boolean;
    /** Steps and transitions with a fault. */
    wrong?: ReadonlySet<string>;
    zoom?: number;
    choose: (key: string, more: boolean) => void;
    /** Opens the name for writing; without it the chart only shows. */
    edit?: (key: string) => void;
    menu?: (e: MouseEvent, key: string) => void;
    /** Whether what is dragged can go behind `at`, or into the line to `to`. */
    takes?: (load: Load, goal: Goal) => boolean;
    drop?: (load: Load, goal: Goal, copy: boolean) => void;
  } = $props();
  const plan = $derived(draw(sequence));
  const at = $derived(new Map(plan.places.map((p) => [p.key, p])));
  let svg = $state<SVGSVGElement>();
  let goal = $state.raw<(Goal & { x: number; y: number }) | null>(null);

  /** Points that take a step: the middle of each line, and every open end. A line of its own leads to a box. */
  function near(load: Load, x: number, y: number) {
    if (!svg || !takes) return null;
    const box = svg.getBoundingClientRect();
    const [px, py] = [(x - box.left) / zoom, (y - box.top) / zoom];
    const all: (Goal & { x: number; y: number })[] = [];
    if (load.kind === "way") for (const p of plan.places) all.push({ at: p.key, x: p.x, y: p.y + 14 });
    else {
      for (const l of plan.lines) {
        const to = at.get(l.to)!;
        all.push({ at: l.from, to: l.to, x: to.x, y: to.y - 9 });
      }
      for (const j of plan.jumps) all.push({ at: j.from, to: j.to, x: j.x, y: j.y + 10 });
      for (const e of plan.ends) all.push({ at: e.key, x: e.x, y: e.y + 10 });
    }
    let best: (typeof all)[number] | null = null;
    let least = 70;
    for (const one of all) {
      const far = Math.hypot(one.x - px, one.y - py);
      if (far < least && takes(load, one)) [best, least] = [one, far];
    }
    return best;
  }
  /** `leave` comes before the drop, so the place is kept. */
  let last: typeof goal = null;
  const target = {
    over: (load: Load, x: number, y: number) => !!(last = goal = near(load, x, y)),
    leave: () => (goal = null),
    drop: (load: Load, copy: boolean) => void (last && drop?.(load, last, copy)),
  };
  const more = (e: MouseEvent | PointerEvent) => e.shiftKey || e.ctrlKey || e.metaKey;
</script>

<div class="chart" use:drag.take={target}>
  <svg bind:this={svg} width={plan.width * zoom} height={plan.height * zoom} viewBox="0 0 {plan.width} {plan.height}" role="group" aria-label={t("Schemat sekwencji")}>
    {#each plan.lines as l (`${l.from}|${l.to}`)}<path class="line" d={l.d} />{/each}
    {#each plan.doubles as d, i (i)}<path class="double" d="M{d.x1} {d.y - 2}H{d.x2}M{d.x1} {d.y + 2}H{d.x2}" />{/each}
    {#each plan.jumps as j (`${j.from}|${j.to}`)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <g class="jump" role="button" tabindex="-1" aria-label={t("Skok do {0}", j.text)} onclick={() => choose(j.to, false)}>
        <path d="M{j.x} {j.y}v16M{j.x - 4} {j.y + 11}l4 7l4 -7" /><text x={j.x + 8} y={j.y + 18}>{j.text}</text>
      </g>
    {/each}
    {#each plan.ends as e (e.key)}<g class="end"><path d="M{e.x} {e.y}v10" /><circle cx={e.x} cy={e.y + 15} r="5.5" /><circle class="in" cx={e.x} cy={e.y + 15} r="2.5" /></g>{/each}
    {#each plan.places as p (p.key)}
      {@const step = isStep(p.key)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <g
        class="node"
        class:chosen={chosen.has(p.key)}
        class:stands={step && stands?.(p.name)}
        class:wrong={wrong.has(p.key)}
        class:lost={p.lost}
        role="button"
        tabindex="-1"
        aria-pressed={chosen.has(p.key)}
        aria-label="{p.key} {p.name}"
        data-key={p.key}
        onclick={(e) => !drag.justNow && choose(p.key, more(e))}
        ondblclick={() => edit?.(p.key)}
        oncontextmenu={(e) => menu?.(e, p.key)}
        onpointerdown={(e) => edit && !more(e) && drag.press(e, { kind: "step", key: p.key }, `${p.key} ${p.name}`)}
      >
        {#if step}
          {#if plan.into.has(p.key)}<path class="arrow" d="M{p.x - BOX / 2 - 14} {p.y - 7}h{BOX / 2 + 14}m-7 -3.5l7 3.5l-7 3.5" /><text class="small" x={p.x - BOX / 2 - 14} y={p.y - 11}>{plan.into.get(p.key)!.join(", ")}</text>{/if}
          <rect class="box" x={p.x - BOX / 2} y={p.y} width={BOX} height="34" />
          {#if p.init}<rect class="inner" x={p.x - BOX / 2 + 3} y={p.y + 3} width={BOX - 6} height="28" />{/if}
          <text class="key" x={p.x - BOX / 2 + 9} y={p.y + 21}>{p.key}</text>
          <text x={p.x - BOX / 2 + 40} y={p.y + 21}>{p.name.length > 15 ? `${p.name.slice(0, 14)}…` : p.name}</text>
          {#each p.rows as [head, text], i (i)}
            <g class="action"><text class="kind" x={p.x + BOX / 2 + 12} y={p.y + 14 + i * 19}>{head}</text><text class="code" x={p.x + BOX / 2 + (head.length > 5 ? 78 : 58)} y={p.y + 14 + i * 19}>{text}</text></g>
          {/each}
        {:else}
          <rect class="hit" x={p.x - 30} y={p.y} width={Math.max(120, p.condition.length * 7 + 60)} height="30" />
          <path class="bar" d="M{p.x - 20} {p.y + 15}h40" />
          <text class="key" x={p.x + 27} y={p.y + 12}>{p.key} <tspan class="name">{p.name}</tspan></text>
          <text class="code" x={p.x + 27} y={p.y + 27}>{p.condition || (sequence.transitions.some((x) => `T${x.number}` === p.key && x.graph) ? t("zawsze") : "")}</text>
        {/if}
      </g>
      {#if edit && chosen.has(p.key)}
        {@const y = p.y + (step ? 34 : 15)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <circle class="lead" cx={p.x} cy={y + 6} r="5.5" onpointerdown={(e) => { e.stopPropagation(); drag.press(e, { kind: "way", from: p.key }, t("Prowadź do…")); }}><title>{t("Przeciągnij do kroku albo przejścia, aby połączyć")}</title></circle>
      {/if}
    {/each}
    {#if goal}<rect class="goal" x={goal.x - 7} y={goal.y - 7} width="14" height="14" />{/if}
  </svg>
</div>

<style>
  .chart {
    min-height: 100%;
    width: max-content;
    min-width: 100%;
  }
  svg {
    display: block;
    font-size: 13px;
    user-select: none;
  }
  text {
    fill: var(--text);
  }
  .line,
  .double,
  .jump path,
  .arrow,
  .end path {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 1.4;
  }
  .node {
    cursor: pointer;
    outline: none;
    touch-action: none;
  }
  .box {
    fill: var(--bg-card);
    stroke: var(--text-strong);
    stroke-width: 1.4;
  }
  .inner {
    fill: none;
    stroke: var(--text-strong);
  }
  .bar {
    stroke: var(--text-strong);
    stroke-width: 4;
  }
  .hit {
    fill: transparent;
  }
  .key {
    font-weight: 600;
  }
  .name {
    font-weight: 400;
  }
  .code,
  .kind {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .kind {
    fill: var(--accent-text);
    font-weight: 600;
  }
  .small {
    fill: var(--text-muted);
    font-size: 12px;
  }
  .jump {
    cursor: pointer;
    outline: none;
  }
  .jump text {
    fill: var(--accent-text);
  }
  .end circle {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 1.4;
  }
  .end .in {
    fill: var(--text-strong);
  }
  .node:hover .box {
    fill: var(--bg-hover);
  }
  .chosen .box {
    fill: var(--accent-soft);
    stroke: var(--accent);
    stroke-width: 2.6;
  }
  .chosen .hit {
    fill: var(--accent-soft);
  }
  .chosen .bar {
    stroke: var(--accent);
  }
  .stands .box {
    fill: var(--green-soft);
    stroke: var(--green);
    stroke-width: 2.6;
  }
  .wrong .box,
  .wrong .bar {
    stroke: var(--cds-text-error);
  }
  .lost {
    opacity: 0.55;
  }
  .lead {
    fill: var(--accent);
    stroke: var(--bg-card);
    cursor: crosshair;
    touch-action: none;
  }
  .goal {
    fill: var(--green);
    stroke: var(--text-strong);
    pointer-events: none;
  }
</style>
