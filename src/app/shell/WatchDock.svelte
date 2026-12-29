<script lang="ts">
  /** The Watch/Force panel beside the editor, or as a window of its own above it. */
  import WatchForceView from "../../features/watch/WatchForceView.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { followPointer } from "./followPointer";

  let dragging = $state(false);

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

{#if plc.watchDock === "docked"}
  <div
    class="watch-col-resizer"
    class:dragging={dragging}
    role="separator"
    aria-orientation="vertical"
    aria-label={t("Resize Watch/Force panel")}
    title={t("Drag to resize Watch / Force panel")}
    onpointerdown={startWatchResize}
  ></div>
  <aside class="watch-dock" style="width:{plc.watchWidth}px" aria-label={t("Watch / Force panel")}>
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
        onclick={() => plc.setWatchDock("hidden")}
      >
        <Icon name="x" size={16} />
      </button>
    </div>
    <div class="watch-dock-body">
      <WatchForceView />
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
      role="group"
      aria-label={t("Floating Watch / Force window controls")}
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
      <WatchForceView />
    </div>
    <div
      class="float-resize"
      role="presentation"
      title={t("Drag to resize")}
      onpointerdown={startFloatResize}
    ></div>
  </div>
{/if}

<style>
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
  .float-resize {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 16px;
    height: 16px;
    cursor: nwse-resize;
    background: linear-gradient(135deg, transparent 50%, var(--border-strong) 50%, var(--border-strong) 60%, transparent 60%, transparent 70%, var(--border-strong) 70%, var(--border-strong) 80%, transparent 80%);
    border-bottom-right-radius: 10px;
    z-index: 5;
  }
</style>
