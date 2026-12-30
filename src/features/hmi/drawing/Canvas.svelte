<script lang="ts">
  /** A screen: used while the program runs, or changed with the mouse and the keyboard. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { tick, untrack } from "svelte";
  import { say } from "../../../shared/stores/announce.svelte";
  import { s7 } from "../../sim7/s7.svelte";
  import { editor } from "../editor/editor.svelte";
  import { asked, boxOf, colorOf, GRID, HANDLES, resizedTurned, snap, type Box, type Handle } from "../hmi";
  import Item from "./Item.svelte";
  import { rooms } from "../signals";
  import { signs } from "./signs.svelte";
  import type { HmiItem, HmiScreen } from "../types";

  let { screen }: { screen: HmiScreen } = $props();
  const { zoom } = $derived(editor);

  const using = $derived(!editor.editing);
  /** Units of the drawing for one pixel. */
  let scale = $state(1);
  let svg = $state<SVGSVGElement>();
  let frame = $state<{ x: number; y: number; w: number; h: number } | null>(null);

  type Drag =
    | { kind: "move"; from: [number, number]; items: HmiItem[]; ids: Set<string>; lead: HmiItem; moved: boolean }
    | { kind: "size"; from: [number, number]; items: HmiItem[]; id: string; box: Box; turn: number; handle: Handle }
    | { kind: "point"; items: HmiItem[]; id: string; at: number }
    | { kind: "frame"; from: [number, number]; kept: string[] };
  let drag: Drag | null = null;

  $effect(() => s7.watchPlant());
  // Of the saved places: while something is dragged, nothing else is asked for.
  $effect(() => s7.wantSaid(asked(screen.items ?? [], editor.symbols, s7.plan)));
  $effect(() => s7.want((screen.items ?? []).flatMap((i) => (i.signals ?? []).flatMap((m) => [m.to, m.second ?? ""]))));
  $effect(() => {
    editor.svg = svg ?? null;
    return () => (editor.svg = null);
  });
  // A button may never stay pressed when nobody holds it any more.
  $effect(() => {
    const letGo = () => s7.letGo();
    window.addEventListener("blur", letGo);
    return () => {
      window.removeEventListener("blur", letGo);
      letGo();
      editor.draft = null;
    };
  });

  const placeOf = (e: MouseEvent): [number, number] => {
    const m = svg!.getScreenCTM()!.inverse();
    return [e.clientX * m.a + e.clientY * m.c + m.e, e.clientX * m.b + e.clientY * m.d + m.f];
  };
  const free = $derived(rooms(editor.items));
  const size = $derived(1 / scale);

  // -- moving about ------------------------------------------------------------------
  let pan: { x: number; y: number; left: number; top: number; moved: boolean } | null = null;
  const ZOOMS = [0.05, 4] as const;
  /** Pixels of one unit right now; the watcher of the size comes a moment later. */
  const pixels = () => svg?.getScreenCTM()?.a || 1;

  /** Another size, with the same place of the drawing under the pointer. */
  async function zoomTo(next: number, at: [number, number], x: number, y: number) {
    editor.zoom = Math.min(ZOOMS[1], Math.max(ZOOMS[0], next));
    await tick();
    const m = svg?.getScreenCTM();
    const view = svg?.parentElement;
    if (!m || !view) return;
    scale = 1 / (m.a || 1);
    view.scrollLeft += at[0] * m.a + m.e - x;
    view.scrollTop += at[1] * m.d + m.f - y;
  }
  /** A listener of its own: only so it may keep the page from scrolling. */
  function wheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      if (!drag) void zoomTo(pixels() * Math.exp(-Math.max(-60, Math.min(60, e.deltaY)) * 0.006), placeOf(e), e.clientX, e.clientY);
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }
  $effect(() => {
    const { goal } = signs;
    const item = goal && (screen.items ?? []).find((i) => i.id === goal.item);
    const view = svg?.parentElement;
    if (!item || !view) return;
    signs.goal = null;
    const b = boxOf(item, editor.symbols);
    const box = view.getBoundingClientRect();
    void zoomTo(Math.max(1, untrack(pixels)), [b.x + b.w / 2, b.y + b.h / 2], box.left + box.width / 2, box.top + box.height / 2);
  });
  function click(e: MouseEvent) {
    if (!using) return;
    const target = e.target as Element;
    const sign = target.closest("[data-sign]")?.getAttribute("data-sign");
    const group = target.closest("[data-group]")?.getAttribute("data-group");
    if (sign) signs.choose(sign);
    else if (group) signs.goal = { item: group };
  }

  function down(e: PointerEvent) {
    if (e.button) return;
    if (using) {
      const view = svg!.parentElement!;
      if (!(e.target as Element).closest('[role="button"]:not([data-sign], [data-group])')) pan = { x: e.clientX, y: e.clientY, left: view.scrollLeft, top: view.scrollTop, moved: false };
      return;
    }
    svg!.parentElement!.focus({ preventScroll: true });
    const target = e.target as Element;
    const from = placeOf(e);
    const items = editor.items;
    const handle = target.getAttribute("data-handle") as Handle | null;
    const point = target.getAttribute("data-point");
    const { one } = editor;
    if (handle && one) drag = { kind: "size", from, items, id: one.id, box: boxOf(one, editor.symbols), turn: one.turn ?? 0, handle };
    else if (point !== null && one) drag = { kind: "point", items, id: one.id, at: Number(point) };
    else {
      const id = target.closest("[data-item]")?.getAttribute("data-item") ?? target.getAttribute("data-box");
      if (id) {
        const had = editor.chosen.has(id);
        if (e.shiftKey) {
          editor.pick(had ? [...editor.chosen].filter((c) => c !== id) : [...editor.chosen, id]);
          return;
        }
        if (!had) editor.pick([id]);
        drag = { kind: "move", from, items, ids: new Set(editor.chosen), lead: items.find((i) => i.id === id)!, moved: false };
      } else {
        drag = { kind: "frame", from, kept: e.shiftKey ? [...editor.chosen] : [] };
        if (!e.shiftKey) editor.pick([]);
      }
    }
    svg!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }

  function move(e: PointerEvent) {
    if (pan) {
      const [dx, dy] = [e.clientX - pan.x, e.clientY - pan.y];
      if (!pan.moved && Math.hypot(dx, dy) < 5) return;
      if (!pan.moved) svg!.setPointerCapture(e.pointerId);
      pan.moved = true;
      svg!.parentElement!.scrollTo(pan.left - dx, pan.top - dy);
      return;
    }
    if (!drag) return;
    const [x, y] = placeOf(e);
    if (drag.kind === "frame") {
      const [a, b] = drag.from;
      frame = { x: Math.min(a, x), y: Math.min(b, y), w: Math.abs(x - a), h: Math.abs(y - b) };
      const f = frame;
      const hit = editor.items.filter((i) => {
        const box = boxOf(i, editor.symbols);
        return box.x >= f.x && box.y >= f.y && box.x + box.w <= f.x + f.w && box.y + box.h <= f.y + f.h;
      });
      editor.pick(new Set([...drag.kept, ...hit.map((i) => i.id)]));
      return;
    }
    if (drag.kind === "point") {
      const { id, at, items } = drag;
      const own = items.find((i) => i.id === id)!;
      const to: [number, number] = [snap(x, e.altKey) - own.x, snap(y, e.altKey) - own.y];
      editor.draft = items.map((i) => (i.id === id ? { ...i, points: i.points!.map((p, n) => (n === at ? to : p)) } : i));
      return;
    }
    const [dx, dy] = [x - drag.from[0], y - drag.from[1]];
    if (drag.kind === "size") {
      const { id, box, turn, handle } = drag;
      const to = resizedTurned(box, turn, handle, dx, dy, e.shiftKey, e.altKey);
      editor.draft = drag.items.map((i) => (i.id === id ? { ...i, ...to } : i));
      return;
    }
    // A click that shakes a little is no move.
    if (!drag.moved && Math.hypot(dx, dy) * size < 3) return;
    drag.moved = true;
    const { lead, ids } = drag;
    const [sx, sy] = [snap(lead.x + dx, e.altKey) - lead.x, snap(lead.y + dy, e.altKey) - lead.y];
    editor.draft = drag.items.map((i) => (ids.has(i.id) ? { ...i, x: i.x + sx, y: i.y + sy } : i));
  }

  function up() {
    const { draft } = editor;
    drag = null;
    pan = null;
    frame = null;
    if (draft) {
      editor.change(() => draft);
      editor.draft = null;
    }
  }
  function cancel() {
    drag = null;
    pan = null;
    frame = null;
    editor.draft = null;
  }

  /** A double click on a track adds a point to it, one on a point takes it away. */
  function twice(e: MouseEvent) {
    const { one } = editor;
    if (using || one?.kind !== "track" || !one.points) return;
    const at = (e.target as Element).getAttribute("data-point");
    if (at !== null) {
      if (one.points.length > 2) editor.set(one.id, { points: one.points.filter((_, n) => n !== Number(at)) });
      return;
    }
    const [x, y] = placeOf(e);
    const to: [number, number] = [snap(x) - one.x, snap(y) - one.y];
    const far = one.points.slice(1).map((b, i) => {
      const a = one.points![i]!;
      return Math.hypot(to[0] - a[0], to[1] - a[1]) + Math.hypot(to[0] - b[0], to[1] - b[1]) - Math.hypot(b[0] - a[0], b[1] - a[1]);
    });
    const leg = far.indexOf(Math.min(...far)) + 1;
    editor.set(one.id, { points: [...one.points.slice(0, leg), to, ...one.points.slice(leg)] });
  }

  /** What is chosen and where it stands, for the one who does not see the frame. */
  function tell() {
    const { one, chosen } = editor;
    if (!one) return say(chosen.size ? t("Zaznaczono elementów: {0}", chosen.size) : t("Nic nie jest zaznaczone"));
    const b = boxOf(one, editor.symbols);
    const tags = [one.track, one.drive, one.value, one.action?.to].filter(Boolean).join(", ");
    const at = editor.items.findIndex((i) => i.id === one.id) + 1;
    say([one.label || one.name || one.text || one.id, tags, t("x {0}, y {1}, {2} na {3}", Math.round(b.x), Math.round(b.y), Math.round(b.w), Math.round(b.h)), t("{0} z {1}", at, editor.items.length)].filter(Boolean).join(", "));
  }
  /** The next element, in the order in which they are drawn. */
  function step(by: 1 | -1) {
    const { items } = editor;
    if (!items.length) return;
    const last = items.findIndex((i) => i.id === [...editor.chosen].at(-1));
    const next = items[last < 0 ? (by > 0 ? 0 : items.length - 1) : (last + by + items.length) % items.length]!;
    editor.pick([next.id]);
    svg?.querySelector(`[data-item="${CSS.escape(next.id)}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  /** Bigger and smaller at the lower right corner, as with the handle there. */
  function grow(dx: number, dy: number) {
    const { one } = editor;
    if (one?.kind !== "symbol") return;
    const b = boxOf(one, editor.symbols);
    editor.set(one.id, { w: Math.max(GRID, b.w + dx), h: Math.max(GRID, b.h + dy) });
  }

  function key(e: KeyboardEvent) {
    if (using) return;
    const far = e.shiftKey ? 1 : GRID;
    const steps: Record<string, [number, number]> = { ArrowLeft: [-far, 0], ArrowRight: [far, 0], ArrowUp: [0, -far], ArrowDown: [0, far] };
    const mod = e.metaKey || e.ctrlKey;
    const k = e.key.toLowerCase();
    if (e.key === "Escape") (cancel(), editor.pick([]));
    else if (e.key === "PageDown" || e.key === "PageUp") step(e.key === "PageDown" ? 1 : -1);
    else if (steps[e.key] && e.altKey) grow(...steps[e.key]!);
    else if (steps[e.key]) editor.move(...steps[e.key]!);
    else if (e.key === "Delete" || e.key === "Backspace") editor.remove();
    else if (mod && k === "c") editor.copy();
    else if (mod && k === "x") (editor.copy(), editor.remove());
    else if (mod && k === "v") editor.paste();
    else if (mod && k === "d") editor.duplicate();
    else if (mod && k === "a") editor.pick(editor.items.map((i) => i.id));
    else if (mod && k === "]") editor.order(true);
    else if (mod && k === "[") editor.order(false);
    else return;
    e.preventDefault();
    e.stopPropagation();
    tell();
  }
  // Handles and counters are as big as before when the picture gets smaller.
  $effect(() => {
    if (!svg) return;
    void screen.width;
    const see = () => (scale = 1 / (svg!.getScreenCTM()?.a || 1));
    const watch = new ResizeObserver(see);
    watch.observe(svg);
    see();
    return () => watch.disconnect();
  });
  const px = $derived(7 * scale);
  const xOf = (h: Handle, w: number) => (h.includes("w") ? 0 : h.includes("e") ? w : w / 2);
  const yOf = (h: Handle, height: number) => (h.includes("n") ? 0 : h.includes("s") ? height : height / 2);
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="canvas" class:fit={!zoom} class:editing={!using} role="application" aria-label={using ? t("Wizualizacja") : t("Edytor wizualizacji. Page Down i Page Up wybierają element, strzałki go przesuwają, Alt i strzałki zmieniają rozmiar.")} tabindex="0" onkeydown={key} use:wheel>
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <svg
    bind:this={svg}
    viewBox="0 0 {screen.width} {screen.height}"
    width={zoom ? screen.width * zoom : undefined}
    height={zoom ? screen.height * zoom : undefined}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={cancel}
    ondblclick={twice}
    onclick={click}
  >
    <defs>
      <pattern id="hmi-unknown" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V8" stroke="#64748b" stroke-width="2" opacity="0.5" /></pattern>
      <pattern id="hmi-grid" width={GRID * 5} height={GRID * 5} patternUnits="userSpaceOnUse"><path d="M{GRID * 5} 0H0V{GRID * 5}" fill="none" stroke="#94a3b8" stroke-width="0.6" opacity="0.4" /></pattern>
    </defs>
    <rect width={screen.width} height={screen.height} fill={colorOf(screen.back) ?? "#eef1f4"} />
    {#if !using}<rect width={screen.width} height={screen.height} fill="url(#hmi-grid)" />{/if}
    {#each editor.items as item (item.id)}
      <Item {item} unit={scale} room={free.get(item.id)} symbols={editor.symbols} {using} onscreen={(id) => editor.open(id)} />
    {/each}
    {#if !using}
      {#each editor.items.filter((i) => editor.chosen.has(i.id)) as i (i.id)}
        {@const b = boxOf(i, editor.symbols)}
        <g transform="translate({b.x} {b.y}){i.kind === 'symbol' && i.turn ? ` rotate(${i.turn} ${b.w / 2} ${b.h / 2})` : ''}">
          <rect class="chosen" data-box={i.id} width={b.w} height={b.h} />
          {#if editor.one && i.kind === "symbol"}
            {#each HANDLES as h (h)}<rect class="handle" data-handle={h} style:cursor="{h}-resize" x={xOf(h, b.w) - px / 2} y={yOf(h, b.h) - px / 2} width={px} height={px} />{/each}
          {/if}
        </g>
        {#if editor.one && i.kind === "track"}
          {#each i.points ?? [] as p, n (n)}<circle class="handle" data-point={n} cx={i.x + p[0]} cy={i.y + p[1]} r={px * 0.8} />{/each}
        {/if}
      {/each}
      {#if frame}<rect class="frame" x={frame.x} y={frame.y} width={frame.w} height={frame.h} />{/if}
    {/if}
  </svg>
</div>

<style>
  .canvas {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    background: var(--bg-canvas);
    outline: none;
  }
  .canvas:focus-visible {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  svg {
    display: block;
    touch-action: none;
  }
  .fit svg {
    width: 100%;
    height: 100%;
  }
  .editing svg {
    cursor: default;
  }
  /* Not --cds-focus: it is white in the dark theme, and the drawing keeps its light paper there. */
  .chosen {
    fill: transparent;
    stroke: #2563eb;
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
    cursor: move;
  }
  .handle {
    fill: #fff;
    stroke: #2563eb;
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
  }
  circle.handle {
    cursor: move;
  }
  .frame {
    fill: rgb(37 99 235 / 0.1);
    stroke: #2563eb;
    stroke-dasharray: 4 3;
    vector-effect: non-scaling-stroke;
  }
  :global(.hmi-blink) {
    animation: hmi-blink 1s steps(1, end) infinite;
  }
  @keyframes -global-hmi-blink {
    50% {
      opacity: 0.25;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    :global(.hmi-blink) {
      animation: none;
    }
  }
</style>
