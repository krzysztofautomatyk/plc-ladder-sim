<script lang="ts">
  /**
   * Host cell for one ladder instruction: labels + click chrome + glyph from registry.
   * Each instruction lives in ../elements/<name>/{definition,glyph}.
   */
  import type { LadderElement } from "../../../shared/lib/types";
  import { formatAddress } from "../lib/addressFormat";
  import { resolveStrokes } from "../lib/strokeColors";
  import {
    getRegistryEntry,
    isCoilType,
    isFbType,
  } from "../elements";

  interface Props {
    element: LadderElement;
    active: boolean;
    powerIn?: boolean;
    energized?: boolean;
    compact?: boolean;
    /** Optional symbolic name shown above the element (e.g. BTN_START). */
    label?: string;
    /** Show ← → move controls (false for wires if desired). */
    canMove?: boolean;
    /** Simulation mode: clicking forces the value instead of editing the program. */
    simulation?: boolean;
    forced?: boolean;
    /** Pointer drag & drop within the network (edit mode). */
    draggable?: boolean;
    dragging?: boolean;
    dropTarget?: boolean;
    onDragPointerDown?: (e: PointerEvent) => void;
    onRemove: () => void;
    onMoveLeft?: () => void;
    onMoveRight?: () => void;
    onMoveUp?: () => void;
    onMoveDown?: () => void;
    onChange: (el: LadderElement) => void;
    onEdit?: () => void;
    onSimulate?: () => void;
    onReleaseForce?: () => void;
  }

  let {
    element,
    active,
    powerIn = false,
    energized = false,
    compact = false,
    label = "",
    canMove = true,
    simulation = false,
    forced = false,
    draggable = false,
    dragging = false,
    dropTarget = false,
    onDragPointerDown,
    onRemove,
    onMoveLeft,
    onMoveRight,
    onMoveUp,
    onMoveDown,
    onEdit,
    onSimulate,
    onReleaseForce,
  }: Props = $props();

  function handlePointerDown(e: PointerEvent) {
    if (!draggable || simulation || e.button !== 0) return;
    onDragPointerDown?.(e);
  }

  const hasAnyMove = $derived(
    !!(onMoveLeft || onMoveRight || onMoveUp || onMoveDown)
  );

  const entry = $derived(getRegistryEntry(element.type));
  const def = $derived(entry.def);
  const Glyph = $derived(entry.Glyph);

  const isCoil = $derived(isCoilType(element.type));
  const isFb = $derived(isFbType(element.type));

  const strokes = $derived(
    resolveStrokes({
      active,
      powerIn,
      energized,
      isCoil,
    })
  );

  const lit = $derived(active || energized);
  /** Left rail stub hot when power arrives; right follows element conduction / coil force. */
  const leftHot = $derived(powerIn || active);
  const rightHot = $derived(
    isCoil ? energized || active : active
  );
  /** Wire stubs bridge cell edge → glyph (glyphs are narrower than the cell). */
  const showThru = $derived(element.type !== "wire");

  const topLabel = $derived(
    def.topLabel(element, formatAddress)
  );
  const bottomLabel = $derived(
    def.bottomLabel(element, formatAddress)
  );

  function openEdit(e: Event) {
    if (simulation) {
      e.preventDefault();
      e.stopPropagation();
      onSimulate?.();
      return;
    }
    // Never open editor when the user is using move/delete chrome
    const t = e.target as HTMLElement | null;
    if (t?.closest?.("button, .move-pad, .del")) return;
    e.preventDefault();
    e.stopPropagation();
    onEdit?.();
  }
</script>

<div
  class="cell"
  class:lit
  class:energized
  class:fb={isFb}
  class:compact
  class:wire-only={element.type === "wire"}
  class:coil={isCoil}
  class:edge={def.cellClass === "edge"}
  class:simulation
  class:forced
  class:dragging
  class:drop-target={dropTarget}
  draggable="false"
  data-element-id={element.id}
  data-drag-allowed={draggable && !simulation ? "true" : undefined}
  data-forced={forced ? "true" : undefined}
  onpointerdowncapture={handlePointerDown}
  onclick={openEdit}
  ondblclick={openEdit}
  onkeydown={(e) => {
    if (e.key === "Enter" || e.key === " ") openEdit(e);
  }}
  role="button"
  tabindex="0"
  title={simulation
    ? forced
      ? "Wymuszone — kliknij, aby zmienić wartość; F = zwolnij"
      : "Kliknij, aby wymusić wartość"
    : "Kliknij, aby edytować · przeciągnij na inny element = równolegle · ‹ › ▲ ▼"}
>
  {#if simulation && forced}
    <button
      type="button"
      class="force-badge"
      title="Wymuszone — kliknij, aby zwolnić"
      aria-label="Zwolnij wymuszenie"
      onclick={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onReleaseForce?.();
      }}
      onpointerdown={(e) => e.stopPropagation()}>F</button
    >
  {/if}
  {#if !simulation && canMove && hasAnyMove}
    <!--
      2×2 pad above glyph. Only stopPropagation (never preventDefault on
      pointerdown) so the button click still fires and the cell edit does not open.
    -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (the click only stops propagation, the buttons inside act) -->
    <div
      class="move-pad"
      role="group"
      aria-label="Move element"
      onpointerdown={(e) => e.stopPropagation()}
      onclick={(e) => e.stopPropagation()}
    >
      <span class="mv-spacer"></span>
      <button
        type="button"
        class="mv"
        title="▲ Branch up (OR / ∥) · coil stack up"
        disabled={!onMoveUp}
        onclick={(e) => {
          e.stopPropagation();
          onMoveUp?.();
        }}
        onpointerdown={(e) => e.stopPropagation()}>▲</button
      >
      <span class="mv-spacer"></span>
      <button
        type="button"
        class="mv"
        title="‹ Left · enter leading OR / ∥ · swap in branch"
        disabled={!onMoveLeft}
        onclick={(e) => {
          e.stopPropagation();
          onMoveLeft?.();
        }}
        onpointerdown={(e) => e.stopPropagation()}>‹</button
      >
      <button
        type="button"
        class="mv"
        title="▼ Branch down (OR / ∥) · coil stack down"
        disabled={!onMoveDown}
        onclick={(e) => {
          e.stopPropagation();
          onMoveDown?.();
        }}
        onpointerdown={(e) => e.stopPropagation()}>▼</button
      >
      <button
        type="button"
        class="mv"
        title="› Right · enter ∥ · exit OR at block edge · swap"
        disabled={!onMoveRight}
        onclick={(e) => {
          e.stopPropagation();
          onMoveRight?.();
        }}
        onpointerdown={(e) => e.stopPropagation()}>›</button
      >
    </div>
  {/if}
  {#if !simulation}
    <button
      type="button"
      class="del"
      onclick={(e) => {
        e.stopPropagation();
        onRemove();
      }}
      onpointerdown={(e) => e.stopPropagation()}
      title="Delete">×</button
    >
  {/if}

  {#if label}
    <div class="label sym" title={label}>{label}</div>
  {/if}

  {#if topLabel && !isFb && element.type !== "wire"}
    <div class="label top" class:hot={lit} class:has-sym={!!label}>{topLabel}</div>
  {/if}

  <!-- Continuity rails: fill empty space between cell edge and glyph (TIA solid bus) -->
  {#if showThru}
    <i class="thru left" class:hot={leftHot} aria-hidden="true"></i>
    <i class="thru right" class:hot={rightHot} aria-hidden="true"></i>
  {/if}

  <div class="glyph">
    <Glyph
      {element}
      strokeIn={strokes.strokeIn}
      strokeOut={strokes.strokeOut}
      strokeBody={strokes.strokeBody}
      fillCoil={strokes.fillCoil}
      sw={strokes.sw}
      {active}
    />
  </div>

  {#if bottomLabel && !isFb}
    <div class="label bot" class:hot={lit}>{bottomLabel}</div>
  {/if}
</div>

<style>
  .cell {
    /* --gw = glyph body width; rails fill (cell − glyph) / 2 on each side */
    --gw: 56px;
    position: relative;
    height: 92px;
    width: 88px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 2;
    cursor: pointer;
    border-radius: 2px;
    overflow: visible;
  }
  .cell:hover {
    outline: 1px dashed var(--accent);
    outline-offset: 1px;
    z-index: 8;
  }
  .cell:focus-visible {
    outline: 2px solid var(--accent);
  }
  .cell.simulation:hover {
    outline: 1px dashed var(--accent);
  }
  .cell[data-drag-allowed="true"] {
    cursor: grab;
    -webkit-user-drag: none;
    user-select: none;
    touch-action: none;
  }
  .cell.dragging {
    opacity: 0.45;
    cursor: grabbing;
  }
  .cell.drop-target {
    outline: 2px dashed var(--wire-hot);
    outline-offset: 2px;
    background: color-mix(in srgb, var(--wire-hot) 12%, transparent);
    border-radius: 4px;
  }

  .force-badge {
    position: absolute;
    top: 2px;
    left: 2px;
    z-index: 9;
    width: 20px;
    height: 18px;
    padding: 0;
    border: 1px solid var(--amber);
    border-radius: 3px;
    background: var(--amber);
    color: #1a1a1a;
    font-size: 10px;
    font-weight: 900;
    line-height: 1;
    cursor: pointer;
  }
  .force-badge:hover {
    filter: brightness(1.1);
  }
  .cell.fb {
    --gw: 130px;
    width: 148px;
    height: 112px;
  }
  .cell.coil {
    --gw: 56px;
    width: 88px;
  }
  .cell.wire-only {
    --gw: 28px;
    width: 40px;
  }
  .cell.edge {
    --gw: 64px;
    width: 96px;
  }
  .cell.compact {
    height: 86px;
    width: 84px;
  }
  .cell.compact.coil {
    width: 84px;
  }

  /*
   * Horizontal power rails through the cell.
   * Glyphs are ~56–64px and centered; without these stubs the bus breaks
   * into short dashes between contacts (empty cell margins).
   * +2px overshoots into the glyph so the join is seamless.
   */
  .thru {
    position: absolute;
    top: 50%;
    height: 2px;
    margin-top: -1px;
    background: var(--wire);
    z-index: 1;
    pointer-events: none;
  }
  .thru.left {
    left: 0;
    width: calc((100% - var(--gw)) / 2 + 2px);
  }
  .thru.right {
    right: 0;
    width: calc((100% - var(--gw)) / 2 + 2px);
  }
  .thru.hot {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 45%, transparent);
  }
  /* Outputs ON in the process image use the normal green power-flow colour. */
  .cell.coil.energized .thru.right {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 40%, transparent);
  }

  /* Cross pad — sits fully inside wider cell, › always visible */
  .move-pad {
    position: absolute;
    top: 2px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 7;
    display: grid;
    grid-template-columns: 22px 22px 22px;
    grid-template-rows: 20px 20px;
    gap: 2px;
    opacity: 0;
    pointer-events: none;
    padding: 2px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 3px;
    box-shadow: var(--shadow-md);
  }
  .mv-spacer {
    width: 22px;
    height: 20px;
  }
  .mv,
  .del {
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text);
    width: 22px;
    height: 20px;
    font-size: 12px;
    line-height: 1;
    padding: 0;
    cursor: pointer;
    border-radius: 2px;
    font-weight: 800;
    pointer-events: auto;
  }
  .del {
    position: absolute;
    top: 2px;
    right: 2px;
    z-index: 7;
    opacity: 0;
    color: var(--text-muted);
  }
  .cell:hover .del,
  .cell:hover .move-pad,
  .cell:focus-within .del,
  .cell:focus-within .move-pad {
    opacity: 1;
    pointer-events: auto;
  }
  .mv:hover:not(:disabled) {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .mv:disabled {
    opacity: 0.3;
    cursor: default;
    color: var(--text-faint);
  }
  .del:hover {
    color: var(--red);
    border-color: var(--red);
  }

  .label {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    font-family: Consolas, "Cascadia Mono", "Courier New", monospace;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-strong);
    white-space: nowrap;
    max-width: 98px;
    overflow: hidden;
    text-overflow: ellipsis;
    z-index: 3;
    line-height: 1.15;
  }
  .label.top {
    bottom: calc(50% + 18px);
  }
  .label.top.has-sym {
    bottom: calc(50% + 12px);
    font-size: 10px;
  }
  .label.bot {
    top: calc(50% + 18px);
    font-size: 9.5px;
    font-weight: 500;
    color: var(--text-muted);
  }
  .label.sym {
    bottom: calc(50% + 28px);
    font-size: 10px;
    font-weight: 800;
    color: var(--text-strong);
    letter-spacing: 0.02em;
    max-width: 120px;
    background: color-mix(in srgb, var(--bg-card) 88%, transparent);
    padding: 0 3px;
    border-radius: 2px;
    z-index: 4;
  }
  .cell.fb .label.sym {
    bottom: calc(50% + 52px);
  }
  .cell.coil .label.sym {
    bottom: calc(50% + 28px);
  }
  .label.hot {
    color: var(--green-text);
  }
  .cell.energized .label.top {
    color: var(--green-text);
    font-weight: 800;
  }
  .cell.energized.coil {
    filter: drop-shadow(0 0 4px color-mix(in srgb, var(--wire-hot) 55%, transparent));
  }

  .glyph {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 36px;
    background: transparent;
    z-index: 2;
  }
  .cell.fb .glyph {
    height: auto;
  }
</style>
