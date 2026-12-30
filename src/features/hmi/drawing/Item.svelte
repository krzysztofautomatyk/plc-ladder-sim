<script lang="ts">
  /** One element of a screen: how it looks now, and in the running picture what it does. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { onDestroy } from "svelte";
  import { DRIVE_STATES } from "../../sim7/plant";
  import { s7 } from "../../sim7/s7.svelte";
  import Art from "./Art.svelte";
  import { along, boxOf, colorOf, rulesOf, shownOf, written } from "../hmi";
  import { blinks, moved } from "./paint";
  import Group from "./Group.svelte";
  import { sets } from "../editor/sets.svelte";
  import { signs } from "./signs.svelte";
  import type { HmiItem, HmiSymbol, Look } from "../types";

  interface Props {
    item: HmiItem;
    symbols: Map<string, HmiSymbol>;
    /** Units of the drawing for one pixel. */
    unit: number;
    /** Room for the name of a group of signals. */
    room?: number;
    /** The picture is used, not changed. */
    using: boolean;
    onscreen: (id: string) => void;
  }
  let { item, symbols, unit, room = Infinity, using, onscreen }: Props = $props();

  const symbol = $derived(symbols.get(item.use ?? ""));
  const box = $derived(boxOf(item, symbols));
  const [w, h] = $derived([box.w, box.h]);
  const rules = $derived(rulesOf(item, symbol));
  const plan = $derived(s7.plan);
  const driveNo = $derived(item.drive ? (plan?.drives ?? []).findIndex((d) => d.name === item.drive) : -1);
  const drive = $derived(item.drive ? (s7.picture?.drives[driveNo] ?? null) : undefined);
  const NONE = { looks: new Map<string, Look>(), unknown: [] as string[] };
  const shown = $derived(s7.on ? shownOf(rules, (when) => s7.said.get(when), drive) : NONE);
  const all = $derived(shown.looks.get(""));
  const move = $derived(moved(all));
  const action = $derived(using ? item.action : undefined);
  /** The set of values that this button writes. */
  const set = $derived(item.action?.do === "apply" ? (item.action.to ?? "") : null);
  const live = $derived(!!action && (set !== null ? !sets.closed(set) : action.do === "screen" || s7.on));
  const more = $derived(set === null ? "" : (sets.one(set)?.proposed ? t("Więcej: propozycja") : t("Więcej")));

  let outer = $state<SVGGElement>();
  $effect(() => {
    if (outer) blinks(outer, !!all?.blink);
  });

  // -- the text and the number --------------------------------------------------
  const color = $derived(colorOf(all?.fill) ?? colorOf(item.color) ?? "#1f2937");
  const size = $derived(item.size ?? 14);
  const read = $derived.by(() => {
    if (!s7.on) return "—";
    if (item.value?.trim() === "@speed") return drive ? written(String(drive.speed), item.decimals ?? 0) : "?";
    const now = s7.said.get(item.value?.trim() ?? "");
    return !now ? "…" : now.error ? "?" : written(now.value, item.decimals);
  });
  const lines = $derived((all?.text ?? (item.kind === "value" ? `${read}${item.unit ? ` ${item.unit}` : ""}` : (item.text ?? ""))).split("\n"));

  // -- the track ------------------------------------------------------------------
  const trackNo = $derived(item.kind === "track" ? (plan?.tracks ?? []).findIndex((t) => t.name === item.track) : -1);
  const track = $derived(plan?.tracks?.[trackNo]);
  const points = $derived(item.points ?? []);
  const wide = $derived(item.width ?? 8);
  const trackDrive = $derived(track?.drive ? s7.picture?.drives[(plan?.drives ?? []).findIndex((d) => d.name === track.drive)] : undefined);
  const spot = (at: number) => along(points, track?.length ? at / track.length : 0);
  const loads = $derived((s7.picture?.carriers ?? []).flatMap((c, i) => (c && c[0] === trackNo ? [{ i, at: c[1] }] : [])));
  const carrier = $derived(symbols.get(item.carrier || "carrier"));
  const load = $derived(carrier ? { w: carrier.w, h: carrier.h } : { w: 18, h: 18 });

  // Wide symbols have room for their label inside.
  const tall = $derived.by(() => {
    const a = ((item.turn ?? 0) * Math.PI) / 180;
    return Math.abs(w * Math.sin(a)) + Math.abs(h * Math.cos(a));
  });
  const inside = $derived(w >= 60 && h >= 26);

  // -- what it does -----------------------------------------------------------------
  let holding = $state(false);
  function down() {
    if (!action || !live || set !== null) return;
    const { to = "", value = "" } = action;
    if (action.do === "hold") {
      holding = true;
      void s7.press(to, value || "TRUE");
    } else if (action.do === "toggle") void s7.write(to, s7.said.get(to)?.value === "TRUE" ? "FALSE" : "TRUE");
    else if (action.do === "set") void s7.write(to, value);
    else if (action.do === "launch") void s7.launch();
    else onscreen(to);
  }
  function up() {
    if (!holding) return;
    holding = false;
    s7.letGo(action?.to ?? item.action?.to);
  }
  /** Only with the click, not with the press: it may ask first. */
  const apply = $derived(using && set !== null ? () => void sets.apply(set) : undefined);
  function openSet(e: Event) {
    e.stopPropagation();
    signs.openSet(set ?? "");
  }
  function key(e: KeyboardEvent, pressed: boolean) {
    if ((!action && !asks) || (e.key !== "Enter" && e.key !== " ")) return;
    e.preventDefault();
    e.stopPropagation();
    if (apply) pressed && !e.repeat && apply();
    else if (asks) pressed && signs.chooseDrive(item.drive ?? "");
    else if (!pressed) up();
    else if (!e.repeat) down();
  }
  onDestroy(up);

  /** A drive without another task tells what stops it. */
  const asks = $derived(using && !action && !!item.drive && item.kind === "symbol");
  const lit = $derived(using && item.kind === "symbol" && !!item.drive && !!signs.lit?.drives.has(item.drive));
  /** For a reader: what a symbol that is only looked at shows by its colours. */
  const told = $derived(
    [
      item.label || item.name || symbol?.name || item.id,
      s7.on && item.drive && drive && DRIVE_STATES()[drive.state],
      ...(s7.on ? rules.filter((r) => r.when && s7.said.get(r.when)?.holds).map((r) => r.when) : []),
    ].filter(Boolean).join(", "),
  );
  const about = $derived([item.name || item.label || item.text || item.id, ...(shown.unknown.length ? [t("Nieznane w programie: {0}", shown.unknown.join(", "))] : [])].join("\n"));
</script>

{#snippet body()}
  {#if item.kind === "symbol"}
    <g transform={item.turn ? `rotate(${item.turn} ${w / 2} ${h / 2})` : undefined}>
      {#if symbol}<Art svg={symbol.svg} {w} {h} looks={shown.looks} />
      {:else}<rect width={w} height={h} fill="#fee2e2" stroke="#dc2626" stroke-dasharray="4 3"><title>{t("Nie ma symbolu „{0}”", item.use)}</title></rect>{/if}
      {#if shown.unknown.length}<rect class="unknown" width={w} height={h} />{/if}
    </g>
    {#if item.label}<text x={w / 2} y={inside ? h / 2 + size * 0.35 : h / 2 + tall / 2 + size} text-anchor="middle" font-size={item.size ?? 12} fill={colorOf(item.color) ?? "#1f2937"}>{item.label}</text>{/if}
  {:else if item.kind === "track"}
    <polyline class="rail" points={points.map((p) => p.join(",")).join(" ")} stroke-width={wide} stroke-dasharray={trackDrive?.state === "fault" ? `${wide * 1.5} ${wide * 1.6}` : undefined} stroke={colorOf(all?.stroke) ?? (trackDrive?.state === "fault" ? "#e0433a" : trackDrive && Math.abs(trackDrive.speed) > 1 ? "#7cc79b" : (colorOf(item.color) ?? "#aeb8be"))} />
    {#each track?.sensors ?? [] as s, n (n)}
      {@const p = spot((s.from + s.until) / 2)}
      {@const now = s7.on ? s7.said.get(s.to) : undefined}
      <circle cx={p.x} cy={p.y} r={Math.max(3, wide * 0.32) * (now?.holds ? 1.5 : 1)} fill={now?.holds ? "#ffd633" : "#4b5760"} stroke="#fff"><title>{s.to}</title></circle>
    {/each}
    {#each track?.stops ?? [] as s, n (n)}
      {@const p = spot(s.at)}
      {@const open = s7.picture?.stops[trackNo]?.[n]}
      <rect transform="translate({p.x} {p.y}) rotate({p.angle})" x="-2" y={-wide} width="4" height={wide * 2} fill={open ? "#22a45d" : "#e0433a"} opacity={open ? 0.45 : 1}><title>{t("Stoper: {0}", s.open)}</title></rect>
    {/each}
    {#each loads as c (c.i)}
      {@const p = spot(c.at)}
      <g transform="translate({p.x} {p.y}) rotate({p.angle}) translate({-load.w / 2} {-load.h / 2})">
        <title>{plan?.carriers?.[c.i]?.name}: {c.at.toFixed(1)} m</title>
        {#if carrier}<Art svg={carrier.svg} w={load.w} h={load.h} looks={NONE.looks} />{/if}
      </g>
    {/each}
    {#if trackDrive?.state === "fault" && points[0]}<text class="fault" x={points[0][0]} y={points[0][1] + wide + 14} font-size="12">{t("usterka")}</text>{/if}
    {#if item.label && points[0]}<text x={points[0][0]} y={points[0][1] - wide - 4} font-size={item.size ?? 12} fill="#1f2937">{item.label}</text>{/if}
  {:else if item.kind === "signals"}
    <Group {item} {unit} {w} {h} {room} {using} />
  {:else}
    <text transform={item.turn ? `rotate(${item.turn})` : undefined} font-size={size} fill={color} text-anchor={item.align || "start"} font-weight={item.kind === "value" ? 600 : undefined}>
      {#each lines as line, n (n)}<tspan x="0" dy={n ? size * 1.2 : 0}>{line || "\u00a0"}</tspan>{/each}
    </text>
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
<g
  bind:this={outer}
  data-item={item.id}
  transform="translate({item.x} {item.y})"
  opacity={all?.opacity}
  display={all?.hide && using ? "none" : undefined}
  class:action={live}
  class:off={!!action && !live}
  class:holding
  class:asks
  role={action || asks ? "button" : using && item.kind === "symbol" ? "img" : undefined}
  tabindex={action || asks ? 0 : undefined}
  aria-label={action ? item.label || item.name || item.id : asks ? t("Napęd {0}: co go zatrzymuje", item.drive) : using && item.kind === "symbol" ? told : undefined}
  onclick={apply ?? (asks ? () => signs.chooseDrive(item.drive ?? "") : undefined)}
  onpointerdown={action && !apply
    ? (e) => {
        if (e.button) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        down();
      }
    : undefined}
  onpointerup={up}
  onpointercancel={up}
  onlostpointercapture={up}
  onkeydown={(e) => key(e, true)}
  onkeyup={(e) => key(e, false)}
  onblur={up}
>
  {#if item.kind !== "signals"}<title>{about}</title>{/if}
  {#if lit}<rect class="lit" x="-5" y="-5" width={w + 10} height={h + 10} rx="5"><title>{t("Traci moment")}</title></rect>{/if}
  <g style:transform={move} style:transform-box={move ? "fill-box" : undefined} style:transform-origin={move ? "center" : undefined}>{@render body()}</g>
</g>
{#if set !== null}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
  <g
    class="more"
    class:using
    transform="translate({item.x + w + 6} {item.y + h / 2 - 11})"
    role={using ? "button" : undefined}
    tabindex={using ? 0 : undefined}
    aria-label={using ? t("Więcej: co ustawia „{0}”", item.label || sets.one(set)?.name || item.id) : undefined}
    onclick={using ? openSet : undefined}
    onkeydown={using
      ? (e) => {
          if (e.key !== "Enter" && e.key !== " ") return;
          e.preventDefault();
          openSet(e);
        }
      : undefined}
  >
    <title>{t("Pokazuje wszystkie zmienne, które ustawia ten przycisk")}</title>
    <rect width={more.length * 6.4 + 14} height="22" rx="11" />
    <text x={more.length * 3.2 + 7} y="15" text-anchor="middle" font-size="11.5">{more}</text>
  </g>
{/if}

<style>
  .rail {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .unknown {
    fill: url(#hmi-unknown);
    stroke: #64748b;
    stroke-dasharray: 3 3;
  }
  .fault {
    fill: #b91c1c;
    font-weight: 700;
  }
  .lit {
    fill: rgb(234 88 12 / 0.2);
    stroke: #c2410c;
    stroke-width: 3;
  }
  /* A listener for the focus makes any of them take it. */
  g:not([role="button"]):focus {
    outline: none;
  }
  .asks,
  .action {
    cursor: pointer;
  }
  .action:hover {
    filter: brightness(0.95);
  }
  .holding {
    filter: brightness(0.85);
  }
  .more rect {
    fill: #fff;
    stroke: #2f6fde;
  }
  .more text {
    fill: #1b4fae;
  }
  .more.using {
    cursor: pointer;
  }
  .more.using:hover rect {
    fill: #e5edfb;
  }
  .off {
    cursor: not-allowed;
  }
  text {
    user-select: none;
  }
</style>
