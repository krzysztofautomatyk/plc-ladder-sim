<script lang="ts">
  /** A group of signals: from afar how many there are, close by each of them with its value. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { s7 } from "../../sim7/s7.svelte";
  import type { S7Signal } from "../../../shared/types/s7";
  import { CELL, columnsOf, HEAD } from "../hmi";
  import { fitting, keyOf, plain, SHAPES, SURE, sureOf, WHAT, type Sure } from "../signals";
  import { signs } from "./signs.svelte";
  import type { HmiItem, Mark } from "../types";

  let { item, unit, w, h, room, using }: { item: HmiItem; /** Units of the drawing for one pixel. */ unit: number; w: number; h: number; /** Up to the next group. */ room: number; using: boolean } = $props();

  const columns = $derived(columnsOf(item));
  const near = $derived(CELL / unit >= 13);
  const named = $derived(1 / unit >= 1.8);

  interface Sign {
    mark: Mark;
    x: number;
    y: number;
    signal: S7Signal | undefined;
    sure: Sure;
  }
  const all = $derived(
    (item.signals ?? []).map((mark, n): Sign => {
      const signal = signs.signal(mark.to);
      return { mark, x: (n % columns) * CELL, y: HEAD + Math.floor(n / columns) * CELL, signal, sure: sureOf(signal, mark) };
    }),
  );
  // In the editor nothing hides, else one would move what one does not see.
  const shown = $derived(using ? all.filter((s) => signs.visible(s.mark)) : all);
  const safe = $derived(shown.filter((s) => s.sure).length);
  const odd = $derived(shown.filter((s) => signs.unusual(s.mark).length).length);
  const lit = $derived(using && shown.some((s) => signs.isLit(s.mark)));
  const dim = $derived(using && !!signs.lit && !lit);

  // From afar a pill keeps a size that one can read.
  const pill = $derived.by(() => {
    const text = `${safe ? `F${safe}` : ""}${safe && shown.length > safe ? " · " : ""}${shown.length > safe ? shown.length - safe : ""}`;
    const [width, height] = [Math.max(w, (text.length * 5.6 + 7) * unit), Math.max(Math.min(h, 22 * unit), 13 * unit)];
    return { text, width, height, x: (w - width) / 2, y: (h - height) / 2 };
  });

  const first = $derived(plain(item.label ?? ""));
  /** Without what the name of the group says already. */
  const short = (s: Sign) => {
    const name = s.mark.label || plain(s.mark.to);
    const own = name.toLowerCase().startsWith(first.toLowerCase()) && name.length > first.length ? name.slice(first.length).replace(/^_/, "") : name;
    return own.length > 11 ? `…${own.slice(-10)}` : own;
  };
  const reading = (s: Sign) => {
    if (!s7.on) return "–";
    const now = s7.value(s.mark.to);
    if (!now) return "?";
    return now.type === "Bool" ? (now.value === "TRUE" ? "1" : "0") : now.value;
  };
  const about = (s: Sign) => {
    const now = s7.on ? s7.value(s.mark.to) : null;
    return [
      `${plain(s.mark.to)}${s.mark.second ? ` + ${plain(s.mark.second)}` : ""}  ${s.signal?.address ?? t("(nie ma go w programie)")}`,
      s.signal?.comment,
      [s.signal ? SHAPES()[s.signal.shape] : "", WHAT()[s.signal?.what ?? ""]].filter(Boolean).join(", "),
      s.sure ? t("Safety: {0}", SURE()[s.sure]) : "",
      now ? t("Wartość: {0}", now.value) : "",
      ...signs.unusual(s.mark),
    ]
      .filter(Boolean)
      .join("\n");
  };
  const many = $derived(`${item.label || t("Sygnały")}${t(": {0}{1}{2}. Kliknij, aby przybliżyć.", shown.length, safe ? t(", w tym safety {0}", safe) : "", odd ? t(", nietypowych {0}", odd) : "")}`);

  /** One stop of Tab for the group: the chosen signal, else the first one. */
  const stop = $derived(Math.max(0, shown.findIndex((s) => keyOf(signs.chosen) === keyOf(s.mark.to))));
  function key(e: KeyboardEvent & { currentTarget: SVGGElement }) {
    if (!using) return;
    const me = e.currentTarget;
    const steps: Record<string, number> = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns };
    if (e.key === "Enter" || e.key === " ") me.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    else if (steps[e.key] && me.dataset.sign) {
      const all = [...me.parentElement!.querySelectorAll<SVGGElement>("[data-sign]")];
      all[all.indexOf(me) + steps[e.key]!]?.focus();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#if shown.length || !using}
  <g class:dim>
    {#if !near}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex (the click is taken by the canvas) -->
      <g data-group={item.id} class="far" class:lit class:proposed={item.proposed} role={using ? "button" : undefined} tabindex={using ? 0 : undefined} aria-label={using ? many : undefined} onkeydown={key}>
        <title>{many}</title>
        <rect class="pill" class:safe={safe > 0} x={pill.x} y={pill.y} width={pill.width} height={pill.height} rx={4 * unit} />
        <text class="count" class:safe={safe > 0} x={w / 2} y={h / 2 + 3.6 * unit} font-size={10 * unit}>{pill.text}</text>
        {#if odd}<circle class="odd" cx={pill.x + pill.width} cy={pill.y} r={3.5 * unit} />{/if}
      </g>
    {:else}
      <rect class="frame" class:proposed={item.proposed} class:lit x="-2" width={w + 4} height={h + 2} rx="4"><title>{item.label}{item.proposed ? t(" (propozycja, jeszcze niezatwierdzona)") : ""}</title></rect>
      <text class="head" x="2" y="11" font-size="11">{fitting(item.label ?? "", room)}</text>
      {#each shown as s, n (s.mark.to)}
        {@const now = reading(s)}
        {@const one = s7.on ? s7.value(s.mark.to) : null}
        {@const two = s7.on && s.mark.second ? s7.value(s.mark.second) : null}
        {@const forced = !!(one?.forced || two?.forced)}
        {@const split = !!one && !!two && one.value !== two.value}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
        <g class="sign" class:on={now === "1"} class:none={now === "?" || now === "–"} class:lit={using && signs.isLit(s.mark)} data-sign={using ? s.mark.to : undefined} role={using ? "button" : undefined} tabindex={using ? (n === stop ? 0 : -1) : undefined} aria-label={using ? about(s) : undefined} onkeydown={key} transform="translate({s.x + CELL / 2} {s.y + CELL / 2 - 1})">
          <title>{about(s)}</title>
          <rect class="room" x={-CELL / 2} y={-CELL / 2} width={CELL} height={CELL} />
          {#if using && keyOf(signs.chosen) === keyOf(s.mark.to)}<rect class="chosen" x="-11.5" y="-11.5" width="23" height="23" rx="4" />{/if}
          {#if s.sure}<path class="ring" class:doubt={s.sure === "name" || s.sure === "stale"} d="M-4.2-10H4.2L10-4.2V4.2L4.2 10H-4.2L-10 4.2V-4.2Z" />{/if}
          {#if (s.signal?.shape ?? "input") === "input"}<circle class="body" r="6.6" />
          {:else if s.signal?.shape === "output"}<rect class="body" x="-6" y="-6" width="12" height="12" />
          {:else if s.signal?.shape === "value"}<rect class="body" x="-9" y="-5" width="18" height="10" rx="5" />
          {:else}<path class="body" d="M0-8L8 0L0 8L-8 0Z" />{/if}
          <text class="value" y="2.9" font-size={now.length > 1 ? Math.max(3.4, 13 / now.length) : 8.5}>{split ? "≠" : now.slice(0, 5)}</text>
          {#if s.sure}<g transform="translate(8 -8)"><circle class="f" r="3.6" /><text class="ftext" y="1.9" font-size="5.4">{s.sure === "name" || s.sure === "stale" ? "?" : "F"}</text></g>{/if}
          {#if forced}<g transform="translate(-8.5 7)"><rect class="lock" x="-3" y="-1.6" width="6" height="4.6" rx="0.8" /><path class="shackle" d="M-1.7-1.6V-3a1.7 1.7 0 0 1 3.4 0v1.4" /></g>
          {:else if signs.given.get(keyOf(s.mark.to))?.assumed}<text class="assumed" x="-9" y="10" font-size="5.6">Z</text>{/if}
          {#if named}<text class="name" y="12.6" font-size={Math.min(4.6, 38 / Math.max(1, short(s).length))}>{short(s)}</text>{/if}
        </g>
      {/each}
    {/if}
  </g>
{/if}

<style>
  text {
    user-select: none;
    pointer-events: none;
  }
  .dim {
    opacity: 0.25;
  }
  .far {
    cursor: zoom-in;
  }
  .pill {
    fill: #fff;
    stroke: #334155;
    stroke-width: 1.2;
    vector-effect: non-scaling-stroke;
  }
  .pill.safe {
    fill: #ffd21f;
    stroke: #111827;
  }
  .proposed .pill,
  .frame.proposed {
    stroke-dasharray: 4 3;
  }
  .count {
    fill: #1f2937;
    font-weight: 700;
    text-anchor: middle;
  }
  .odd {
    fill: #e0433a;
    stroke: #fff;
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .frame {
    fill: rgb(255 255 255 / 0.82);
    stroke: #94a3b8;
    stroke-width: 0.8;
  }
  .frame.proposed {
    stroke: #7c3aed;
    stroke-width: 1.2;
  }
  .lit > .pill,
  .frame.lit {
    stroke: #c2410c;
    stroke-width: 3;
  }
  .head {
    fill: #334155;
    font-weight: 600;
  }
  .far:focus-visible .pill,
  .sign:focus-visible .room {
    outline: none;
    stroke: #2563eb;
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .sign {
    cursor: pointer;
  }
  .room {
    fill: transparent;
  }
  .sign:hover .room {
    fill: rgb(37 99 235 / 0.14);
  }
  .sign.lit .room {
    fill: rgb(234 88 12 / 0.35);
  }
  .chosen {
    fill: none;
    stroke: #2563eb;
    stroke-width: 1.8;
  }
  .ring {
    fill: #ffd21f;
    stroke: #111827;
    stroke-width: 0.9;
  }
  .ring.doubt {
    fill: #fff5c2;
    stroke-dasharray: 2.2 1.6;
  }
  .body {
    fill: #fff;
    stroke: #1f2937;
    stroke-width: 1.1;
  }
  .on .body {
    fill: #1f2937;
  }
  .none .body {
    fill: url(#hmi-unknown) #e5e7eb;
    stroke-dasharray: 2 1.5;
  }
  .value {
    fill: #1f2937;
    font-weight: 700;
    text-anchor: middle;
  }
  .on .value {
    fill: #fff;
  }
  .f {
    fill: #111827;
  }
  .ftext {
    fill: #ffd21f;
    font-weight: 800;
    text-anchor: middle;
  }
  .lock {
    fill: #b45309;
  }
  .shackle {
    fill: none;
    stroke: #b45309;
    stroke-width: 1;
  }
  .assumed {
    fill: #6d28d9;
    font-weight: 800;
    text-anchor: middle;
  }
  .name {
    fill: #1f2937;
    text-anchor: middle;
  }
</style>
