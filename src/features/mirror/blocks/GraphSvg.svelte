<script lang="ts">
  /** A LAD or FBD network, drawn as the editor of TIA Portal shows it. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { layoutGraph, textWidth } from "./graphLayout";
  import { mirror } from "../mirror.svelte";
  import { pinKey, type PinValues } from "../../sim7/live";
  import { touches } from "./operands";
  import type { MirrorGraph } from "../../../shared/types/mirror";

  let { graph, ladder = false, marked = "", network = 0, live }: { graph: MirrorGraph; ladder?: boolean; marked?: string; network?: number; live?: PinValues } = $props();
  const plan = $derived(layoutGraph(graph, ladder, (text) => mirror.shown(text), !!live));
  /** `true`, `false` or nothing for a bit; the values of a simulated CPU. */
  const flow = (part: number, pin: string) => (!live ? "" : !part ? "hot" : ({ TRUE: "hot", FALSE: "cold" }[live.get(pinKey(part, pin)) ?? ""] ?? ""));
  /** For the value behind the last operand above a box. */
  const spare = $derived(live ? 60 : 0);
  const valueAt = (part: number, pin: string) => live?.get(pinKey(part, pin)) ?? "";
  const path = (points: [number, number][]) => points.map(([x, y], i) => `${i ? "L" : "M"}${x} ${y}`).join("");
  const hit = (text: string) => !!marked && text.toLowerCase().includes(marked);
  const chosen = (text: string) => !!mirror.selected && touches(text, mirror.selected);
  /** The wires at the pins of the marked variable are marked with it. */
  const kindOfCall = (call: string | undefined) => (call === "FB" ? "fb" : call === "FC" ? "fc" : "");
  /** Block of an operand such as `"DB".Member`. */
  const blockOf = (text: string) => text.match(/^"([^"]+)"/)?.[1] ?? "";
</script>

{#snippet operand(text: string, shown: string, x: number, y: number, anchor: "start" | "middle" | "end")}
  {@const block = blockOf(text)}
  {@const width = textWidth(shown)}
  {@const tag = mirror.tagOf(text)}
  {#if chosen(text)}
    <rect class="chosen" x={anchor === "end" ? x - width - 3 : anchor === "middle" ? x - width / 2 - 3 : x - 3} y={y - 11} width={width + 6} height="15" rx="3" />
  {/if}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <text
    class="operand"
    class:local={text.startsWith("#")}
    class:hit={hit(text)}
    class:strong={chosen(text)}
    {x}
    {y}
    text-anchor={anchor}
    role="button"
    tabindex="-1"
    onclick={() => mirror.select(text)}
    ondblclick={() => {
      mirror.select(text, true);
      if (block) mirror.goTo(block);
    }}>{shown}<title>{t("{0}{1} — kliknij, aby zaznaczyć wszędzie{2}", text, tag ? ` ${tag.address} ${mirror.tr(tag.comment)}` : "", block ? t("; dwa razy, aby otworzyć {0}", block) : "")}</title></text
  >
{/snippet}

<svg width={plan.width + spare} height={plan.height + 6} viewBox="0 -4 {plan.width + spare} {plan.height + 6}" role="img" aria-label={t("Sieć {0}", ladder ? 'LAD' : 'FBD')}>
  {#each plan.wires as wire, i (i)}<path class="wire {flow(wire.from, wire.out)}" d={path(wire.points)} />{/each}
  {#each plan.boxes as box (box.id)}
    <g transform="translate({box.x} {box.y})">
      {#each box.above as { text, shown }, i (i)}
        {@render operand(text, shown, box.width / 2, -6 - (box.above.length - 1 - i) * 15, "middle")}
        {@const value = i === box.above.length - 1 || !box.part?.instance ? valueAt(box.id, box.part?.reads?.operand === text ? "operand" : "bit") : ""}
        {#if value}<text class="now {flow(box.id, box.part?.reads?.operand === text ? 'operand' : 'bit')}" x={box.width / 2 + textWidth(shown) / 2 + 6} y={-6 - (box.above.length - 1 - i) * 15}>{value}</text>{/if}
      {/each}
      {#if box.shape === "contact"}
        <path class="glyph" d="M0 12H10M20 12H30M10 3V21M20 3V21" />
        {#if box.title === "/"}<path class="glyph" d="M8 21L22 3" />
        {:else if box.title}<text class="mark" x="15" y="16" text-anchor="middle">{box.title}</text>{/if}
      {:else if box.shape === "coil"}
        <path class="glyph" d="M0 12H6M24 12H30M10 3Q3 12 10 21M20 3Q27 12 20 21" />
        <text class="mark" x="15" y="16" text-anchor="middle">{box.title}</text>
      {:else}
        <rect class="box {kindOfCall(box.part?.call)}" class:hit={hit(box.title)} width={box.width} height={box.height} rx="2" />
        {#if box.part?.call && mirror.byName.has(box.title.toLowerCase())}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <text class="title link" x={box.width / 2} y="15" text-anchor="middle" role="link" tabindex="-1" onclick={() => mirror.goTo(box.title, network, box.id)}
            >{box.title}<title>{t("Wejdź do {0}", box.title)}</title></text
          >
        {:else}
          <text class="title" x={box.width / 2} y="15" text-anchor="middle">{box.title}</text>
        {/if}
        {#if box.note}<text class="note" x={box.width / 2} y="28" text-anchor="middle">{box.note}</text>{/if}
      {/if}
      {#each box.left as pin (pin.name)}
        {#if pin.text}
          <path class="wire {flow(box.id, pin.name)}" d="M{-14} {pin.y}H0" />
          {@render operand(pin.text, pin.shown, -18, pin.y + 4, "end")}
          {#if valueAt(box.id, pin.name)}<text class="now {flow(box.id, pin.name)}" x="-18" y={pin.y + 14} text-anchor="end">{valueAt(box.id, pin.name)}</text>{/if}
        {:else if box.shape === "box" && !graph.wires.some((w) => w[2] === box.id && w[3] === pin.name)}
          <path class="wire open" d="M-10 {pin.y}H0" />
        {/if}
        {#if pin.negated}<circle class="not" cx="-4" cy={pin.y} r="3.6" />{/if}
        {#if pin.label}<text class="pin" x="6" y={pin.y + 4}>{pin.label}</text>{/if}
      {/each}
      {#each box.right as pin (pin.name)}
        {#if pin.text}
          <path class="wire {flow(box.id, pin.name)}" d="M{box.width} {pin.y}h14" />
          {@render operand(pin.text, pin.shown, box.width + 18, pin.y + 4, "start")}
          {#if valueAt(box.id, pin.name)}<text class="now {flow(box.id, pin.name)}" x={box.width + 18} y={pin.y + 14}>{valueAt(box.id, pin.name)}</text>{/if}
        {/if}
        {#if pin.negated}<circle class="not" cx={box.width + 4} cy={pin.y} r="3.6" />{/if}
        {#if pin.label}<text class="pin" x={box.width - 6 - textWidth(pin.label) * 0} y={pin.y + 4} text-anchor="end">{pin.label}</text>{/if}
      {/each}
    </g>
  {/each}
</svg>

<style>
  svg {
    display: block;
    font-family: var(--font-mono);
    font-size: 11px;
  }
  .wire {
    fill: none;
    stroke: var(--wire);
    stroke-width: 1.3;
  }
  /* As TIA Portal shows a program that runs. */
  .wire.hot {
    stroke: var(--wire-hot);
    stroke-width: 2.2;
  }
  .wire.cold {
    stroke: var(--accent);
    stroke-dasharray: 5 3;
  }
  text.now {
    fill: var(--purple);
    font-size: 10px;
    font-weight: 700;
  }
  text.now.hot {
    fill: var(--green-text);
  }
  text.now.cold {
    fill: var(--text-muted);
  }
  .open {
    stroke: var(--border-strong);
  }
  .glyph {
    fill: none;
    stroke: var(--wire);
    stroke-width: 1.6;
  }
  .box {
    fill: var(--glyph-fill);
    stroke: var(--border-strong);
    stroke-width: 1.2;
  }
  .fb {
    fill: color-mix(in srgb, var(--s7-fb) 13%, var(--glyph-fill));
    stroke: var(--s7-fb);
  }
  .fc {
    fill: color-mix(in srgb, var(--s7-fc) 13%, var(--glyph-fill));
    stroke: var(--s7-fc);
  }
  .operand {
    cursor: pointer;
  }
  .operand:hover {
    text-decoration: underline;
  }
  .chosen {
    fill: var(--s7-mark);
  }
  text.strong {
    fill: var(--s7-mark-text);
    font-weight: 700;
  }
  .not {
    fill: var(--glyph-fill);
    stroke: var(--wire);
    stroke-width: 1.2;
  }
  text {
    fill: var(--text);
  }
  .title {
    font-weight: 700;
    fill: var(--text-strong);
  }
  .note,
  .pin {
    fill: var(--text-muted);
    font-size: 10px;
  }
  .mark {
    font-size: 9.5px;
    font-weight: 700;
  }
  .local {
    fill: var(--green-text);
  }
  .link {
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
    fill: var(--accent-text);
  }
  text.hit {
    fill: var(--amber-text);
    font-weight: 700;
  }
  rect.hit {
    stroke: var(--amber);
    stroke-width: 2.5;
  }
</style>
