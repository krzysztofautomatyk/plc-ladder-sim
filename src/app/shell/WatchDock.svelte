<script lang="ts">
  /** The Watch/Force panel beside the editor, or as a window of its own above it. */
  import { mirror } from "../../features/mirror/mirror.svelte";
  import S7Watch from "../../features/sim7/S7Watch.svelte";
  import WatchForceView from "../../features/watch/WatchForceView.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { followPointer } from "./followPointer";

  let dragging = $state(false);
  /** On a narrow window the panel would hide the output coils, so it opens above the editor only when it is asked for. */
  const NARROW = 1200;
  let windowWidth = $state(NARROW);
  let peek = $state(false);
  const narrow = $derived(windowWidth < NARROW);
  $effect(() => {
    if (!narrow) peek = false;
  });

  let strip = $state<HTMLButtonElement>();
  /** The panel above the editor goes away, and the focus back to the button that opened it. */
  function unpeek() {
    peek = false;
    strip?.focus({ preventScroll: true });
  }
  function onPeekKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || !narrow || e.defaultPrevented) return;
    e.stopPropagation();
    unpeek();
  }

  /** Arrows for the ones who do not use a mouse; Shift goes faster. */
  function arrows(e: KeyboardEvent, move: (dx: number, dy: number) => void) {
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!way || e.target !== e.currentTarget) return;
    e.preventDefault();
    e.stopPropagation();
    const step = e.shiftKey ? 80 : 20;
    move(way[0]! * step, way[1]! * step);
  }

  function startWatchResize(e: PointerEvent) {
    const width = plc.watchWidth;
    dragging = true;
    followPointer(e, (dx) => plc.setWatchWidth(width - dx), () => (dragging = false));
  }

  function startFloatDrag(e: PointerEvent) {
    if ((e.target as HTMLElement | null)?.closest("button")) return;
    const { x, y } = plc.watchFloating;
    followPointer(e, (dx, dy) => plc.setWatchFloating({ x: x + dx, y: y + dy }));
  }

  function startFloatResize(e: PointerEvent) {
    e.stopPropagation();
    const { width, height } = plc.watchFloating;
    followPointer(e, (dx, dy) => plc.setWatchFloating({ width: width + dx, height: height + dy }));
  }
</script>

<svelte:window bind:innerWidth={windowWidth} />

{#snippet tables()}
  {#if mirror.id}
    <div class="both">
      <S7Watch />
      <WatchForceView />
    </div>
  {:else}
    <WatchForceView />
  {/if}
{/snippet}

{#if plc.watchDock === "docked" && narrow}
  <button
    type="button"
    class="watch-strip"
    bind:this={strip}
    aria-expanded={peek}
    title={peek ? t("Hide Watch / Force panel") : t("Watch / Force panel")}
    onclick={() => (peek = !peek)}
  >
    <Icon name="eye" size={16} /> <span>{t("Watch / Force")}</span>
  </button>
{/if}

{#if plc.watchDock === "docked" && (!narrow || peek)}
  {#if !narrow}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="watch-col-resizer"
    tabindex="0"
    aria-valuenow={plc.watchWidth}
    aria-valuemin={260}
    aria-valuemax={720}
    onkeydown={(e) => arrows(e, (dx) => dx && plc.setWatchWidth(plc.watchWidth - dx))}
    class:dragging={dragging}
    role="separator"
    aria-orientation="vertical"
    aria-label={t("Resize Watch/Force panel")}
    title={t("Drag to resize Watch / Force panel")}
    onpointerdown={startWatchResize}
  ></div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Escape only; the × does the same) -->
  <aside class="watch-dock" onkeydown={onPeekKey} class:above={narrow} style="width:{plc.watchWidth}px" aria-label={t("Watch / Force panel")}>
    <div class="watch-dock-header">
      <span class="watch-dock-title">{t("Watch / Force")}</span>
      <button
        type="button"
        class="icon-btn"
        title={t("Undock Watch / Force (floating)")}
        aria-label={t("Undock Watch / Force")}
        onclick={() => plc.setWatchDock("floating")}
      >
        <Icon name="undock" size={16} />
      </button>
      <button
        type="button"
        class="icon-btn"
        title={t("Hide Watch / Force panel")}
        aria-label={t("Hide Watch / Force panel")}
        onclick={() => (narrow ? unpeek() : plc.setWatchDock("hidden"))}
      >
        <Icon name="x" size={16} />
      </button>
    </div>
    <div class="watch-dock-body">
      {@render tables()}
    </div>
  </aside>
{/if}

{#if plc.watchDock === "floating"}
  <div
    class="watch-floating"
    role="dialog"
    aria-label={t("Floating Watch / Force panel")}
    style="left:{plc.watchFloating.x}px; top:{plc.watchFloating.y}px; width:{plc.watchFloating.width}px; height:{plc.watchFloating.height}px"
  >
    <div
      class="watch-dock-header"
      role="toolbar"
      tabindex="0"
      aria-label={t("Floating Watch / Force window controls")}
      onkeydown={(e) => arrows(e, (dx, dy) => plc.setWatchFloating({ x: plc.watchFloating.x + dx, y: plc.watchFloating.y + dy }))}
      onpointerdown={startFloatDrag}
      title={t("Drag to move")}
    >
      <span class="watch-dock-title">{t("Watch / Force")}</span>
      <button
        type="button"
        class="icon-btn"
        title={t("Dock Watch / Force on the right")}
        aria-label={t("Dock Watch / Force")}
        onclick={() => plc.setWatchDock("docked")}
      >
        <Icon name="dock" size={16} />
      </button>
      <button
        type="button"
        class="icon-btn"
        title={t("Hide Watch / Force panel")}
        aria-label={t("Hide Watch / Force panel")}
        onclick={() => plc.setWatchDock("hidden")}
      >
        <Icon name="x" size={16} />
      </button>
    </div>
    <div class="watch-float-body">
      {@render tables()}
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="float-resize"
      role="separator"
      tabindex="0"
      aria-valuenow={plc.watchFloating.width}
      aria-valuemin={280}
      aria-valuemax={windowWidth}
      aria-label={t("Rozmiar panelu, strzałki zmieniają szerokość i wysokość")}
      title={t("Drag to resize")}
      onkeydown={(e) =>
        arrows(e, (dx, dy) => plc.setWatchFloating({ width: plc.watchFloating.width + dx, height: plc.watchFloating.height + dy }))}
      onpointerdown={startFloatResize}
    ></div>
  </div>
{/if}

<style>
  .watch-strip {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 32px;
    padding: 12px 0;
    flex-shrink: 0;
    border: 0;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    color: var(--text);
    font-size: 13px;
    writing-mode: vertical-rl;
    cursor: pointer;
  }
  .watch-strip:hover {
    background: var(--accent-soft);
  }
  .watch-dock.above {
    position: absolute;
    top: 0;
    right: 32px;
    bottom: 0;
    z-index: 400;
    max-width: calc(100vw - 80px);
    box-shadow: var(--shadow-md);
  }
  .watch-dock-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .watch-dock-body > :global(*) {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  /* One panel to scroll: the variables of the S7, and the memory of Watch and Modbus below them. */
  .both > :global(.wf-view) {
    height: auto;
    overflow: visible;
  }
  .float-resize {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 24px;
    height: 24px;
    cursor: nwse-resize;
    background: linear-gradient(135deg, transparent 50%, var(--border-strong) 50%, var(--border-strong) 60%, transparent 60%, transparent 70%, var(--border-strong) 70%, var(--border-strong) 80%, transparent 80%);
    border-bottom-right-radius: 10px;
    z-index: 5;
  }
</style>
