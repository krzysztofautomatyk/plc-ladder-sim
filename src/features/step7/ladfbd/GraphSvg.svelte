<script lang="ts">
  /** A LAD or FBD network, drawn as the editor of TIA Portal shows it. */
  import { t } from "../../../shared/i18n/index.svelte";
  import type { Snippet } from "svelte";
  import { layoutGraph, textWidth, type Layout } from "./graphLayout";
  import type { Label } from "./shapes";
  import { mirror } from "../../mirror/mirror.svelte";
  import { formats } from "../../../shared/stores/formats.svelte";
  import { hasFormats } from "../../../shared/lib/valueFormat";
  import { pinKey, type PinValues } from "../../sim7/live";
  import { isName, power } from "./power";
  import { touches } from "../../mirror/blocks/operands";
  import type { MirrorGraph, MirrorPart } from "../../../shared/types/mirror";

  interface Props {
    graph: MirrorGraph;
    scale?: number;
    ladder?: boolean;
    marked?: string;
    network?: number;
    live?: PinValues;
    /** The value that an operand is forced to. */
    held?: (operand: string) => string | undefined;
    /** Boxes that differ from another version of the network, by the number of the part. */
    marks?: ReadonlyMap<number, "added" | "removed" | "changed">;
    /** While values are looked at: a click on an element or its variable. */
    act?: (e: MouseEvent, part: MirrorPart, name: string) => void;
    /** Laid out already, by the editor. */
    drawn?: Layout;
    /** The editor draws its marks over the network and takes the clicks. */
    children?: Snippet;
  }
  let { graph, ladder = false, marked = "", network = 0, live, held, scale = 1.2, marks, act, drawn, children }: Props = $props();
  const plan = $derived(drawn ?? layoutGraph(graph, ladder, (text) => mirror.shown(text), !!live));
  const lit = $derived(power(graph, live, held));
  /** A pin with a bit is lit like the bit; one with another value is only a line. */
  const flow = (part: number, pin: string) => ({ TRUE: "hot", FALSE: "cold" })[live?.get(pinKey(part, pin))?.value ?? ""] ?? "";
  /** For the value behind the last operand above a box. */
  const spare = $derived(live ? 60 : 0);
  const valueAt = (part: number, pin: string) => live?.get(pinKey(part, pin));
  const block = $derived(mirror.items.get(mirror.current ?? 0)?.name ?? "");
  const path = (points: [number, number][]) => points.map(([x, y], i) => `${i ? "L" : "M"}${x} ${y}`).join("");
  const hit = (text: string) => !!marked && text.toLowerCase().includes(marked);
  const chosen = (text: string) => !!mirror.selected && touches(text, mirror.selected);
  /** The wires at the pins of the marked variable are marked with it. */
  const kindOfCall = (call: string | undefined) => (call === "FB" ? "fb" : call === "FC" ? "fc" : "");
  /** The variable of a contact, a coil or a comparison; a box has one at each pin. */
  const ownName = (part: MirrorPart | null | undefined) => part?.reads?.operand ?? part?.writes?.operand?.[0] ?? "";
  /** Block of an operand such as `"DB".Member`. */
  const blockOf = (text: string) => text.match(/^"([^"]+)"/)?.[1] ?? "";
</script>

{#snippet hole(shown: string, kind: Label["hole"], x: number, y: number, anchor: "start" | "middle" | "end")}
  <text class="hole" class:must={kind === "!"} {x} {y} text-anchor={anchor}>{shown}</text>
{/snippet}
{#snippet now(text: string, part: number, pin: string, x: number, y: number, anchor: "start" | "end" = "start")}
  {@const at = isName(text) ? valueAt(part, pin) : undefined}
  {#if at}
    {@const shown = formats.show(at.value, at.type, text, block)}
    {@const width = textWidth(shown) + 8}
    {@const many = hasFormats(at.type)}
    <rect class="chip {flow(part, pin)}" x={anchor === "end" ? x - width + 4 : x - 4} y={y - 10} {width} height="13" rx="3" />
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_tabindex -->
    <text class="now {flow(part, pin)}" class:many {x} {y} text-anchor={anchor} role={many ? "button" : undefined} tabindex={many ? -1 : undefined} onclick={(e) => formats.ask(e, at.value, at.type, text, block)} oncontextmenu={(e) => formats.ask(e, at.value, at.type, text, block)}
      >{shown}{#if many}<title>{t("Kliknij, aby zmienić format: dziesiętnie, szesnastkowo, binarnie")}</title>{/if}</text
    >
  {/if}
{/snippet}
{#snippet operand(text: string, shown: string, x: number, y: number, anchor: "start" | "middle" | "end", part?: MirrorPart | null)}
  {@const block = blockOf(text)}
  {@const width = textWidth(shown)}
  {@const tag = mirror.tagOf(text)}
  {#if chosen(text)}
    <rect class="chosen" x={anchor === "end" ? x - width - 3 : anchor === "middle" ? x - width / 2 - 3 : x - 3} y={y - 11} width={width + 6} height="15" rx="3" />
  {/if}
  {@const force = held?.(text)}
  {#if force !== undefined}
    {@const left = anchor === "end" ? x - width : anchor === "middle" ? x - width / 2 : x + width + 16}
    <g class="force"><title>{t("Wymuszone: {0}", force)}</title><rect x={left - 15} y={y - 10} width="12" height="13" rx="2" /><text x={left - 9} {y} text-anchor="middle">F</text></g>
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
    onclick={(e) => {
      if (act && part) act(e, part, text);
      else mirror.select(text);
    }}
    oncontextmenu={(e) => part && act?.(e, part, text)}
    ondblclick={() => {
      if (act) return;
      mirror.select(text, true);
      if (block) mirror.goTo(block);
    }}>{shown}<title>{act && part ? t("Kliknij, aby zmienić wartość. Prawy przycisk: wymuś") : t("{0}{1} — kliknij, aby zaznaczyć wszędzie{2}", text, tag ? ` ${tag.address} ${mirror.tr(tag.comment)}` : "", block ? t("; dwa razy, aby otworzyć {0}", block) : "")}</title></text
  >
{/snippet}

<svg width={(plan.width + spare) * scale} height={(plan.height + 6) * scale} viewBox="0 -4 {plan.width + spare} {plan.height + 6}" role="img" aria-label={t("Sieć {0}", ladder ? 'LAD' : 'FBD')}>
  {#each plan.wires as wire, i (i)}<path class="wire {live ? lit.line([wire.from, wire.out], ...(wire.also ?? [])) : ""}" d={path(wire.points)} />{/each}
  {#each plan.boxes as box (box.id)}
    {@const on = live && box.part ? lit.symbol(box.part) : ""}
    <!-- As in TIA Portal the colour says what the bit of a contact or a coil is. -->
    {@const plain = box.shape === "contact" || box.shape === "coil"}
    <g transform="translate({box.x} {box.y})">
      {#if marks?.has(box.id)}{@const above = box.above.length * 15}<rect class="differs {marks.get(box.id)}" x="-6" y={-6 - above} width={box.width + 12} height={box.height + 12 + above + (box.below ? 15 : 0)} rx="3" />{/if}
      {#each box.above as l, i (i)}
        {@const y = -6 - (box.above.length - 1 - i) * 15}
        {#if l.text}{@render operand(l.text, l.shown, box.width / 2, y, "middle", box.part)}{:else}{@render hole(l.shown, l.hole, box.width / 2, y, "middle")}{/if}
        {#if l.text && l.pin !== "instance" && !plain}{@render now(l.text, box.id, l.pin, box.width / 2 + textWidth(l.shown) / 2 + 9, y)}{/if}
      {/each}
      {#if box.below}
        {@const l = box.below}
        {#if l.text}{@render operand(l.text, l.shown, box.width / 2, box.height + 15, "middle", box.part)}{:else}{@render hole(l.shown, l.hole, box.width / 2, box.height + 15, "middle")}{/if}
        {#if l.text}{@render now(l.text, box.id, l.pin, box.width / 2 + textWidth(l.shown) / 2 + 9, box.height + 15)}{/if}
      {/if}
      {#if box.shape === "contact"}
        <path class="glyph {on}" d="M0 12H10M20 12H30M10 3V21M20 3V21" />
        {#if box.title === "/"}<path class="glyph {on}" d="M8 21L22 3" />
        {:else if box.title}<text class="mark {on}" x="15" y="16" text-anchor="middle">{box.title}</text>{/if}
      {:else if box.shape === "coil"}
        <path class="glyph {on}" d="M0 12H6M24 12H30M10 3Q3 12 10 21M20 3Q27 12 20 21" />
        <text class="mark {on}" x="15" y="16" text-anchor="middle">{box.title}</text>
      {:else if box.shape === "compare"}
        <path class="glyph {on}" d="M0 12H6M42 12H48M6 0V24M42 0V24" />
        <text class="sign {on}" x="24" y="10" text-anchor="middle">{box.title}</text>
        <text class="note" x="24" y="21" text-anchor="middle">{box.note}</text>
      {:else}
        <rect class="box {kindOfCall(box.part?.call)} {on}" class:hit={hit(box.title)} width={box.width} height={box.height} rx="2" />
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
          {@render operand(pin.text, pin.shown, -18, pin.y + 4, "end", box.part)}
          {@render now(pin.text, box.id, pin.name, -18, pin.y - 9, "end")}
        {:else if box.shape === "box" && !graph.wires.some((w) => w[2] === box.id && w[3] === pin.name)}
          <path class="wire open" d="M-14 {pin.y}H0" />
          {#if pin.shown}{@render hole(pin.shown, pin.hole, -18, pin.y + 4, "end")}{/if}
        {/if}
        {#if pin.negated}<circle class="not" cx="-4" cy={pin.y} r="3.6" />{/if}
        {#if pin.label}<text class="pin" x="6" y={pin.y + 4}>{pin.label}</text>{/if}
      {/each}
      {#each box.right as pin (pin.name)}
        {#if pin.text}
          <path class="wire {flow(box.id, pin.name)}" d="M{box.width} {pin.y}h14" />
          {@render operand(pin.text, pin.shown, box.width + 18, pin.y + 4, "start", box.part)}
          {@render now(pin.text, box.id, pin.name, box.width + 18, pin.y - 9)}
        {:else if pin.shown}
          <path class="wire open" d="M{box.width} {pin.y}h14" />
          {@render hole(pin.shown, pin.hole, box.width + 18, pin.y + 4, "start")}
        {/if}
        {#if pin.negated}<circle class="not" cx={box.width + 4} cy={pin.y} r="3.6" />{/if}
        {#if pin.label}<text class="pin" x={box.width - 6} y={pin.y + 4} text-anchor="end">{pin.label}</text>{/if}
      {/each}
      {#if act && box.part}
        {@const { part } = box}
        <rect class="act" data-act={box.id} width={box.width} height={box.height} role="button" tabindex="0" aria-label={t("{0}: wartość i zmiana", ownName(part) || box.title) + (plain && on ? ` (${valueAt(part.id, "operand")?.value ?? on})` : "")} onclick={(e) => act(e, part, ownName(part))} oncontextmenu={(e) => act(e, part, ownName(part))} ondblclick={() => part.call && mirror.goTo(part.name, network, box.id)} onkeydown={(e) => {
          if (e.key !== "Enter" && e.key !== " ") return;
          e.preventDefault();
          const at = e.currentTarget.getBoundingClientRect();
          act(new MouseEvent("click", { clientX: at.left, clientY: at.bottom }), part, ownName(part));
        }} />
      {/if}
    </g>
  {/each}
  {@render children?.()}
</svg>

<style>
  svg {
    display: block;
    font-family: var(--font-mono);
    font-size: 11px; /* 13 px on the screen, see `scale` */
    letter-spacing: 0;
  }
  .wire {
    fill: none;
    stroke: var(--wire);
    stroke-width: 1.3;
  }
  /* As TIA Portal shows a program that runs. */
  .wire.hot {
    stroke: var(--wire-hot);
    stroke-width: 2.8;
  }
  .wire.cold {
    stroke: var(--accent);
    stroke-dasharray: 5 3;
  }
  /* A value has a filled field and a colour of its own; the name of a variable never has. */
  .chip {
    fill: var(--purple-soft);
    stroke: var(--purple);
    stroke-width: 0.8;
  }
  .chip.hot {
    fill: var(--green-solid);
    stroke: var(--green-solid);
  }
  .chip.cold {
    fill: var(--accent-soft);
    stroke: var(--accent);
  }
  text.now {
    fill: var(--purple);
    font-size: 11px;
    font-weight: 600;
  }
  text.now.many {
    cursor: pointer;
  }
  text.now.many:hover {
    text-decoration: underline;
  }
  text.now.hot {
    fill: var(--cds-text-on-color);
  }
  text.now.cold {
    fill: var(--accent-text);
  }
  .glyph.hot,
  .box.hot {
    stroke: var(--wire-hot);
  }
  .glyph.hot {
    stroke-width: 2.8;
  }
  .box.hot {
    stroke-width: 2.2;
  }
  .glyph.cold,
  .box.cold {
    stroke: var(--accent);
    stroke-dasharray: 5 3;
  }
  .glyph.cold {
    stroke-width: 2;
    stroke-dasharray: 3 2;
  }
  .mark.hot,
  .sign.hot {
    fill: var(--green-text);
  }
  .force rect {
    fill: var(--amber);
  }
  .force text {
    fill: var(--bg-card);
    font-size: 10px;
    font-weight: 700;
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
  .act {
    fill: transparent;
    cursor: pointer;
    outline: none;
  }
  .act:hover,
  .act:focus-visible {
    fill: color-mix(in srgb, var(--accent) 14%, transparent);
    stroke: var(--accent);
  }
  .differs {
    fill: var(--amber-soft);
    stroke: var(--amber-text);
    stroke-width: 2;
  }
  .differs.added {
    fill: var(--green-soft);
    stroke: var(--green-text);
  }
  .differs.removed {
    fill: var(--red-soft);
    stroke: var(--red-text);
    stroke-dasharray: 5 3;
  }
  .chosen {
    fill: var(--s7-mark);
  }
  text.strong {
    fill: var(--s7-mark-text);
    font-weight: 600;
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
    font-weight: 600;
    fill: var(--text-strong);
  }
  .note,
  .pin {
    fill: var(--text-muted);
    font-size: 10px;
  }
  .mark {
    font-size: 9.5px;
    font-weight: 600;
  }
  .sign {
    font-weight: 600;
    fill: var(--text-strong);
  }
  .hole {
    fill: var(--text-faint);
  }
  .hole.must {
    fill: var(--cds-text-error);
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
    font-weight: 600;
  }
  rect.hit {
    stroke: var(--amber);
    stroke-width: 2.5;
  }
</style>
