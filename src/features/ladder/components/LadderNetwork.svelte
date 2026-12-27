<script lang="ts">
  import { onDestroy } from "svelte";
  /**
   * TIA-style network (9/10 target):
   * - dense series cells
   * - coils right-justified against right rail
   * - continuous power-flow coloring
   * - OR branches above series
   */
  import type {
    Address,
    ForceRecord,
    LadderElement,
    PaletteKind,
    RungNode,
    Rung as RungType,
  } from "../../../shared/lib/types";
  import LadderElementHost from "./LadderElementHost.svelte";
  import { elementIsForced } from "../lib/simulation";
  import { isCoilNode } from "../lib/ladderEdit";
  import {
    seriesPowerIn,
    seriesPowerOut,
    splitRungElements,
  } from "../lib/ladderLayout";
  import type { MoveDir } from "../lib/ladderMove";

  interface Props {
    rung: RungType;
    networkNo: number;
    selected: boolean;
    selectedBranch?: number | null;
    selectedParallel?: { groupId: string; branch: number } | null;
    active: boolean;
    isElementActive: (id: string) => boolean;
    isEnergized?: (addr: Address) => boolean;
    labelFor?: (id: string, el?: LadderElement) => string;
    online?: boolean;
    /** Why the engine refused the program, when the refusal names this network. */
    error?: string;
    /** Simulation mode: read-only program, clicks force values. */
    simulation?: boolean;
    forces?: ForceRecord[];
    onSimulateElement?: (el: LadderElement) => void;
    onReleaseElementForce?: (el: LadderElement) => void;
    onDropParallel?: (draggedId: string, targetId: string) => void;
    onSelect: () => void;
    onSelectBranch: (branchIdx: number) => void;
    onSelectParallelBranch: (groupId: string, branchIdx: number) => void;
    onAddParallelBranch: (groupId: string) => void;
    onRemoveParallelBranch: (groupId: string, branchIdx: number) => void;
    onRemoveParallelGroup: (groupId: string) => void;
    onRemove: () => void;
    onComment: (c: string) => void;
    onAddKind: (kind: PaletteKind) => void;
    onRemoveElement: (id: string) => void;
    /** Unified move: left | right | up | down */
    onMove: (id: string, dir: MoveDir) => void;
    canMove: (id: string, dir: MoveDir) => boolean;
    onChangeElement: (el: LadderElement) => void;
    onAddOrBranch: () => void;
    onRemoveOrBranch: (branchIdx: number) => void;
    onAddToOrBranch: (branchIdx: number, kind: PaletteKind) => void;
    onRemoveFromOrBranch: (branchIdx: number, elementId: string) => void;
    onChangeOrElement: (branchIdx: number, el: LadderElement) => void;
    onEditElement: (el: LadderElement, orBranch: number | null) => void;
  }

  let {
    rung,
    networkNo,
    selected,
    selectedBranch = null,
    selectedParallel = null,
    active,
    isElementActive,
    isEnergized = () => false,
    labelFor = () => "",
    online = false,
    error = "",
    simulation = false,
    forces = [],
    onSimulateElement,
    onReleaseElementForce,
    onDropParallel,
    onSelect,
    onSelectBranch,
    onSelectParallelBranch,
    onAddParallelBranch,
    onRemoveParallelBranch,
    onRemoveParallelGroup,
    onRemove,
    onComment,
    onAddKind,
    onRemoveElement,
    onMove,
    canMove,
    onChangeElement,
    onAddOrBranch,
    onRemoveOrBranch,
    onAddToOrBranch,
    onRemoveFromOrBranch,
    onChangeOrElement,
    onEditElement,
  }: Props = $props();

  /** Build move handlers — re-evaluated each render against live canMove. */
  function moveProps(id: string) {
    const left = canMove(id, "left");
    const right = canMove(id, "right");
    const up = canMove(id, "up");
    const down = canMove(id, "down");
    return {
      onMoveLeft: left ? () => onMove(id, "left") : undefined,
      onMoveRight: right ? () => onMove(id, "right") : undefined,
      onMoveUp: up ? () => onMove(id, "up") : undefined,
      onMoveDown: down ? () => onMove(id, "down") : undefined,
    };
  }

  const split = $derived(splitRungElements(rung.elements ?? []));

  /** Full series order for power: left then right (coil last) */
  const series = $derived([...split.left, ...split.right]);

  const anyActive = $derived(
    series.some((e) => isElementActive(e.id)) ||
      (rung.or_branches ?? []).some((b) => b.some((e) => isElementActive(e.id)))
  );

  /** Right rail hot if any output coil is active */
  const rightPower = $derived(split.right.some((e) => isElementActive(e.id)));

  /** True when at least one parallel OR branch fully conducts. */
  const orMerges = $derived(
    (rung.or_branches ?? []).some((b) => b.length > 0 && pout(b, b.length - 1))
  );

  /** Power leaving the OR merge (or the left rail when there is no OR block). */
  const feedLeft = $derived(rung.or_branches?.length ? online && orMerges : online);

  /** Power at end of left logic (feeds all parallel coils) */
  const feedCoils = $derived(
    online &&
      (split.left.length
        ? pout(split.left, split.left.length - 1)
        : rung.or_branches?.length
          ? orMerges
          : true)
  );

  let netEl = $state<HTMLDivElement | undefined>(undefined);
  let draggingId = $state<string | null>(null);
  let dropTargetId = $state<string | null>(null);
  let pointerDrag: {
    id: string;
    startX: number;
    startY: number;
    active: boolean;
    previousSelect: string;
  } | null = null;
  let suppressClickTimer: ReturnType<typeof setTimeout> | undefined;

  function canDragElement(el: LadderElement): boolean {
    return !simulation && el.type !== "wire" && !isCoilNode(el);
  }

  function suppressNextClick() {
    const swallow = (ev: MouseEvent) => {
      ev.preventDefault();
      ev.stopPropagation();
      window.removeEventListener("click", swallow, true);
    };
    window.addEventListener("click", swallow, true);
    if (suppressClickTimer) clearTimeout(suppressClickTimer);
    suppressClickTimer = setTimeout(() => {
      window.removeEventListener("click", swallow, true);
    }, 250);
  }

  function onPointerMove(e: PointerEvent) {
    const drag = pointerDrag;
    if (!drag) return;
    if (!drag.active) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < 5) return;
      drag.active = true;
      draggingId = drag.id;
      dropTargetId = null;
      drag.previousSelect = document.body.style.userSelect;
      document.body.style.userSelect = "none";
    }
    e.preventDefault();
    const under = document.elementFromPoint(e.clientX, e.clientY) as Element | null;
    const cell = under?.closest("[data-element-id]") as HTMLElement | null;
    let next: string | null = null;
    if (
      cell &&
      netEl?.contains(cell) &&
      cell.getAttribute("data-drag-allowed") === "true"
    ) {
      const id = cell.dataset.elementId ?? null;
      if (id && id !== drag.id) next = id;
    }
    if (dropTargetId !== next) dropTargetId = next;
  }

  function endPointerDrag(commit: boolean) {
    const drag = pointerDrag;
    pointerDrag = null;
    window.removeEventListener("pointermove", onPointerMove);
    window.removeEventListener("pointerup", onPointerUp);
    window.removeEventListener("pointercancel", onPointerCancel);
    if (!drag) return;
    if (!drag.active) return;
    document.body.style.userSelect = drag.previousSelect;
    const target = dropTargetId;
    draggingId = null;
    dropTargetId = null;
    suppressNextClick();
    if (commit && target && target !== drag.id) onDropParallel?.(drag.id, target);
  }

  function onPointerUp() {
    endPointerDrag(true);
  }
  function onPointerCancel() {
    endPointerDrag(false);
  }

  function startPointerDrag(e: PointerEvent, el: LadderElement) {
    if (!canDragElement(el) || e.button !== 0) return;
    endPointerDrag(false);
    pointerDrag = {
      id: el.id,
      startX: e.clientX,
      startY: e.clientY,
      active: false,
      previousSelect: "",
    };
    window.addEventListener("pointermove", onPointerMove, { passive: false });
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
  }

  onDestroy(() => {
    endPointerDrag(false);
    if (suppressClickTimer) clearTimeout(suppressClickTimer);
  });

  function elementDragProps(el: LadderElement) {
    return {
      draggable: canDragElement(el),
      dragging: draggingId === el.id,
      dropTarget: dropTargetId === el.id,
      onDragPointerDown: (e: PointerEvent) => startPointerDrag(e, el),
    };
  }

  function onDrop(e: DragEvent) {
    if (simulation) return;
    e.preventDefault();
    const kind = e.dataTransfer?.getData("application/x-lad-kind") as PaletteKind | undefined;
    if (kind) onAddKind(kind);
  }
  function onDragOver(e: DragEvent) {
    if (simulation) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
  }
  function onBranchDrop(e: DragEvent, bi: number) {
    if (simulation) return;
    e.preventDefault();
    e.stopPropagation();
    const kind = e.dataTransfer?.getData("application/x-lad-kind") as PaletteKind | undefined;
    if (kind && kind !== "or_branch") onAddToOrBranch(bi, kind);
  }

  function nodeConducts(n: RungNode): boolean {
    if (n.type === "parallel") {
      return n.branches.some((b) => b.length > 0 && b.every((e) => isElementActive(e.id)));
    }
    return isElementActive(n.id);
  }
  function pin(els: RungNode[], i: number) {
    return seriesPowerIn(els, i, nodeConducts);
  }
  function pout(els: RungNode[], i: number) {
    return seriesPowerOut(els, i, nodeConducts);
  }
  function energ(el: LadderElement): boolean {
    if ("address" in el && el.address) return isEnergized(el.address);
    return false;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (the Network N button does the same from the keyboard) -->
<div
  class="net"
  class:selected
  class:online={active || anyActive}
  class:invalid={!!error}
  bind:this={netEl}
  data-rung-id={rung.id}
  ondrop={onDrop}
  ondragover={onDragOver}
  onclick={onSelect}
  role="group"
  aria-label={`Network ${networkNo}${selected ? " (selected)" : ""}`}
>
  <header class="hdr" class:selected>
    <button
      type="button"
      class="badge"
      class:selected
      aria-pressed={selected}
      onclick={(e) => {
        e.stopPropagation();
        onSelect();
      }}
      title="Selected network — insert target"
    >
      Network {networkNo}
      {#if selected}<span class="sel-mark">●</span>{/if}
    </button>
    <input
      class="title"
      value={rung.comment}
      readonly={simulation}
      oninput={(e) => {
        if (!simulation) onComment(e.currentTarget.value);
      }}
      onclick={(e) => e.stopPropagation()}
      placeholder="Network comment…"
    />
    {#if !simulation}
      <button
        type="button"
        class="btn"
        onclick={(e) => {
          e.stopPropagation();
          onAddOrBranch();
        }}
        title="Parallel OR branch">∥ OR</button
      >
      <button
        type="button"
        class="btn danger"
        onclick={(e) => {
          e.stopPropagation();
          onRemove();
        }}>✕</button
      >
    {/if}
  </header>

  {#if error}
    <p class="net-error" role="alert">{error}</p>
  {/if}

  <div class="body">
    <!-- Left power rail: energized when PLC online -->
    <div class="rail" class:hot={online || anyActive}></div>

    <div class="center">
      <div class="bus main">
        <div class="flow">
          {#if series.length === 0 && !rung.or_branches?.length}
            <div class="placeholder">Press 1–8 or use the toolbar to insert an instruction…</div>
          {:else}
            <!-- feed from left rail (always live in RUN) -->
            <i class="seg s0" class:hot={online}></i>

            {#if rung.or_branches?.length}
              <!-- Inline parallel OR block (contacts tied between two vertical buses) -->
              <div
                class="par"
                role="group"
                aria-label="Parallel OR block"
                ondrop={(e) => onBranchDrop(e, 0)}
                ondragover={onDragOver}
              >
                <div class="par-lbus" class:hot={online}></div>
                <div class="par-rows">
                  {#each rung.or_branches as branch, bi (bi)}
                    {@const bActive = branch.some((e) => isElementActive(e.id))}
                    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (.branch-sel does the same from the keyboard) -->
                    <div
                      class="par-row"
                      class:sel={selectedBranch === bi}
                      ondrop={(e) => onBranchDrop(e, bi)}
                      ondragover={onDragOver}
                      onclick={(e) => {
                        e.stopPropagation();
                        onSelectBranch(bi);
                      }}
                      role="group"
                      aria-label={`OR branch ${bi + 1}`}
                      title="Click to select this OR branch"
                    >
                      {#if !simulation}
                        <button
                          type="button"
                          class="branch-sel"
                          aria-pressed={selectedBranch === bi}
                          aria-label={`Network ${networkNo}: select OR branch ${bi + 1}`}
                          title="Select this OR branch — insert target"
                          onclick={(e) => {
                            e.stopPropagation();
                            onSelectBranch(bi);
                          }}>{selectedBranch === bi ? "●" : "○"}</button
                        >
                      {/if}
                      <i class="seg jin" class:hot={online || bActive}></i>
                      {#each branch as el, ei (el.id)}
                        {#if ei > 0}
                          <i class="seg" class:hot={pout(branch, ei - 1)}></i>
                        {/if}
                        <LadderElementHost
                          element={el}
                          label={labelFor(el.id, el)}
                          active={isElementActive(el.id)}
                          powerIn={online && pin(branch, ei)}
                          energized={energ(el)}
                          compact
                          simulation={simulation}
                          forced={elementIsForced(el, forces)}
                          onSimulate={() => onSimulateElement?.(el)}
                          onReleaseForce={() => onReleaseElementForce?.(el)}
                          onRemove={() => onRemoveFromOrBranch(bi, el.id)}
                          {...moveProps(el.id)}
                          {...elementDragProps(el)}
                          onChange={(e) => onChangeOrElement(bi, e)}
                          onEdit={() => onEditElement(el, bi)}
                        />
                      {/each}
                      <i
                        class="seg jout"
                        class:hot={branch.length ? pout(branch, branch.length - 1) : false}
                      ></i>
                      {#if !simulation && (rung.or_branches?.length ?? 0) > 1}
                        <button
                          type="button"
                          class="btn tiny rm branch-rm"
                          title="Remove this OR branch"
                          onclick={(e) => {
                            e.stopPropagation();
                            onRemoveOrBranch(bi);
                          }}>×</button
                        >
                      {/if}
                    </div>
                  {/each}
                </div>
                <div class="par-rbus" class:hot={online && orMerges}></div>
              </div>
              <i class="seg mergeout" class:hot={feedLeft}></i>
            {/if}

            {#each split.left as node, ei (node.id)}
              {#if ei > 0}
                <i class="seg" class:hot={pout(split.left, ei - 1)}></i>
              {/if}
              {#if node.type === "parallel"}
                {@const pfeed = ei === 0 ? feedLeft : online && pin(split.left, ei)}
                <div class="par inline" role="group" aria-label="Parallel group">
                  <div class="par-lbus" class:hot={pfeed}></div>
                  <div class="par-rows">
                    {#each node.branches as branch, bi (bi)}
                      {@const psel =
                        !!selectedParallel &&
                        selectedParallel.groupId === node.id &&
                        selectedParallel.branch === bi}
                      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (.branch-sel does the same from the keyboard) -->
                      <div
                        class="par-row"
                        class:sel={psel}
                        onclick={(e) => {
                          e.stopPropagation();
                          onSelectParallelBranch(node.id, bi);
                        }}
                        title="Click to select parallel branch"
                      >
                        {#if !simulation}
                          <button
                            type="button"
                            class="branch-sel"
                            aria-pressed={psel}
                            aria-label={`Network ${networkNo}: select parallel branch ${bi + 1}`}
                            title="Select this parallel branch — insert target"
                            onclick={(e) => {
                              e.stopPropagation();
                              onSelectParallelBranch(node.id, bi);
                            }}>{psel ? "●" : "○"}</button
                          >
                        {/if}
                        <i class="seg jin" class:hot={pfeed}></i>
                        {#each branch as el, ci (el.id)}
                          {#if ci > 0}
                            <i class="seg" class:hot={isElementActive(branch[ci - 1].id)}></i>
                          {/if}
                          <LadderElementHost
                            element={el}
                            label={labelFor(el.id, el)}
                            active={isElementActive(el.id)}
                            powerIn={pfeed && (ci === 0 || isElementActive(branch[ci - 1].id))}
                            energized={energ(el)}
                            compact
                            simulation={simulation}
                            forced={elementIsForced(el, forces)}
                            onSimulate={() => onSimulateElement?.(el)}
                            onReleaseForce={() => onReleaseElementForce?.(el)}
                            onRemove={() => onRemoveElement(el.id)}
                            {...moveProps(el.id)}
                            {...elementDragProps(el)}
                            onChange={onChangeElement}
                            onEdit={() => onEditElement(el, null)}
                          />
                        {/each}
                        <i
                          class="seg jout"
                          class:hot={branch.length
                            ? isElementActive(branch[branch.length - 1].id)
                            : false}
                        ></i>
                        {#if !simulation && node.branches.length > 1}
                          <button
                            type="button"
                            class="btn tiny rm branch-rm"
                            title="Remove this branch"
                            onclick={(e) => {
                              e.stopPropagation();
                              onRemoveParallelBranch(node.id, bi);
                            }}>×</button
                          >
                        {/if}
                      </div>
                    {/each}
                    {#if !simulation}
                      <button
                        type="button"
                        class="add-branch"
                        title="Add a parallel branch"
                        onclick={(e) => {
                          e.stopPropagation();
                          onAddParallelBranch(node.id);
                        }}>＋ branch</button
                      >
                    {/if}
                  </div>
                  <div class="par-rbus" class:hot={online && nodeConducts(node)}></div>
                </div>
              {:else}
                <LadderElementHost
                  element={node}
                  label={labelFor(node.id, node)}
                  active={isElementActive(node.id)}
                  powerIn={ei === 0 ? feedLeft : online && pin(split.left, ei)}
                  energized={energ(node)}
                  simulation={simulation}
                  forced={elementIsForced(node, forces)}
                  onSimulate={() => onSimulateElement?.(node)}
                  onReleaseForce={() => onReleaseElementForce?.(node)}
                  onRemove={() => onRemoveElement(node.id)}
                  {...moveProps(node.id)}
                  {...elementDragProps(node)}
                  onChange={onChangeElement}
                  onEdit={() => onEditElement(node, null)}
                />
              {/if}
            {/each}

            <!-- Long run to right-hand coil column (TIA) -->
            <i class="seg grow" class:hot={feedCoils}></i>

            {#if split.right.length === 0}
              <i class="seg s1" class:hot={feedCoils}></i>
            {:else}
              <!-- Multiple outputs stacked vertically (one under another) -->
              <div class="coil-stack">
                <div class="coil-vbus" class:hot={feedCoils} aria-hidden="true"></div>
                {#each split.right as el, ri (el.id)}
                  <div class="coil-row">
                    <i class="seg coil-in" class:hot={feedCoils}></i>
                    <LadderElementHost
                      element={el}
                      label={labelFor(el.id, el)}
                      active={isElementActive(el.id)}
                      powerIn={feedCoils}
                      energized={energ(el)}
                      simulation={simulation}
                      forced={elementIsForced(el, forces)}
                      onSimulate={() => onSimulateElement?.(el)}
                      onReleaseForce={() => onReleaseElementForce?.(el)}
                      onRemove={() => onRemoveElement(el.id)}
                      {...moveProps(el.id)}
                      {...elementDragProps(el)}
                      onChange={onChangeElement}
                      onEdit={() => onEditElement(el, null)}
                    />
                    <i
                      class="seg s1"
                      class:hot={isElementActive(el.id) || energ(el)}
                    ></i>
                  </div>
                  {#if ri < split.right.length - 1}
                    <div class="coil-gap" aria-hidden="true"></div>
                  {/if}
                {/each}
              </div>
            {/if}
          {/if}
        </div>
      </div>
    </div>

    <div class="rail" class:hot={rightPower || (online && series.length === 0)}></div>
  </div>
</div>

<style>
  .net {
    margin: 0 10px 10px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
    box-shadow: var(--shadow-sm);
    cursor: pointer;
    transition:
      border-color 0.12s ease,
      box-shadow 0.12s ease;
  }
  .net:hover:not(.selected) {
    border-color: var(--border-strong);
  }
  /* Power-flow green — only when not the insert-target network */
  .net.online:not(.selected) {
    border-color: color-mix(in srgb, var(--green) 50%, var(--border));
  }
  /* Active editing target — high-contrast amber frame (beats online green) */
  .net.selected {
    border: 1px solid color-mix(in srgb, var(--accent) 60%, var(--border));
    box-shadow: 0 0 0 2px var(--accent-soft);
    background: color-mix(in srgb, var(--accent) 3%, var(--bg-card));
  }

  .net.invalid {
    border-color: var(--red-text);
    box-shadow: 0 0 0 1px var(--tia-fault);
  }
  .net-error {
    margin: 0;
    padding: 4px 8px;
    border-bottom: 1px solid var(--red);
    background: var(--red-soft);
    color: var(--red-text);
    font-size: 12px;
    font-weight: 600;
  }

  .hdr {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 8px;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--border-subtle);
  }
  .hdr.selected {
    background: var(--accent-soft);
    border-bottom-color: var(--accent);
  }
  .badge {
    border: 0;
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-strong);
    background: transparent;
    padding: 2px 5px;
    border-radius: 5px;
    flex-shrink: 0;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .badge:hover {
    background: var(--bg-hover);
  }
  .badge.selected {
    background: transparent;
    color: var(--text-strong);
    box-shadow: none;
  }
  .sel-mark {
    font-size: 8px;
    line-height: 1;
    color: var(--accent);
    opacity: 1;
  }
  .badge:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .title {
    flex: 1;
    border: 1px solid transparent;
    background: transparent;
    font-size: 11px;
    padding: 2px 6px;
    min-width: 0;
    color: var(--text-muted);
  }
  .title:focus {
    outline: none;
    border-color: var(--border);
    background: var(--bg-card);
  }
  .btn {
    border: 1px solid var(--border);
    background: var(--bg-card);
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 2px;
    cursor: pointer;
    color: var(--text);
  }
  .btn:hover {
    border-color: var(--accent);
  }
  .btn.danger {
    color: var(--red-text);
  }
  .btn.tiny {
    padding: 0 5px;
    margin-left: 4px;
    z-index: 4;
    height: 20px;
  }

  .body {
    display: flex;
    align-items: stretch;
    background: var(--bg-card);
    min-height: 76px;
    padding: 4px 0;
  }

  .rail {
    width: 5px;
    flex-shrink: 0;
    background: var(--wire);
    margin: 6px 0;
    border-radius: 1px;
    align-self: stretch;
    min-height: 76px;
    z-index: 3;
  }
  .rail:first-child {
    margin-left: 10px;
  }
  .rail:last-child {
    margin-right: 10px;
  }
  .rail.hot {
    background: var(--wire-hot);
    box-shadow: 0 0 8px color-mix(in srgb, var(--wire-hot) 50%, transparent);
  }

  .center {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .bus {
    position: relative;
    min-height: 80px;
  }
  .bus.main {
    min-height: 84px;
  }

  .flow {
    display: flex;
    align-items: center;
    min-height: 80px;
    width: 100%;
    padding: 0 2px;
  }

  /* Wire segments — continuous 2px power bus between cells */
  .seg {
    display: block;
    width: 16px;
    height: 2px;
    background: var(--wire);
    flex-shrink: 0;
    align-self: center;
    /* slight overdraw removes 1px hairline gaps at flex joins */
    margin: 0 -0.5px;
  }
  .seg.s0 {
    width: 14px;
    margin-left: 0;
  }
  .seg.s1 {
    width: 14px;
    margin-right: 0;
  }
  .seg.grow {
    flex: 1 1 auto;
    min-width: 40px;
    width: auto;
    margin: 0;
  }
  .seg.hot {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 45%, transparent);
  }
  .placeholder {
    width: 100%;
    text-align: center;
    font-size: 11px;
    color: var(--text-faint);
    font-style: italic;
  }

  /* Inline parallel OR block: rows between a left bus and a merge bus */
  .par {
    display: flex;
    align-items: stretch;
    flex-shrink: 0;
    align-self: center;
  }
  .par-lbus,
  .par-rbus {
    width: 2px;
    background: var(--wire);
    flex-shrink: 0;
    align-self: stretch;
    z-index: 1;
  }
  .par-lbus.hot,
  .par-rbus.hot {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 45%, transparent);
  }
  .par-rows {
    display: flex;
    flex-direction: column;
    justify-content: center;
    /* Width = widest branch; short rows stretch to this via width:100% */
    min-width: 0;
  }
  .par-row {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 76px;
    padding: 2px 0;
    box-sizing: border-box;
  }
  .par-row.sel {
    background: var(--accent-soft);
    outline: 1px dashed var(--accent);
    outline-offset: -2px;
  }
  .par-row .seg.jin {
    width: 12px;
    margin-left: 0;
    flex-shrink: 0;
  }
  /*
   * Grow jout fills empty space on SHORT branches so the power line always
   * reaches the right merge bus (TIA: open rail after last contact).
   */
  .par-row .seg.jout {
    flex: 1 1 auto;
    min-width: 12px;
    width: auto !important;
    margin-right: 0;
    margin-left: 0;
  }
  .branch-rm {
    position: absolute;
    right: 2px;
    top: 2px;
    z-index: 5;
    opacity: 0;
  }
  .par-row:hover .branch-rm,
  .par-row.sel .branch-rm,
  .branch-rm:focus-visible {
    opacity: 1;
  }
  /*
   * Keyboard way to pick a branch. The bottom-left corner is free: the move pad
   * and a cell's × sit at the top. It must stay above .cell:hover (z-index 8).
   */
  .branch-sel {
    position: absolute;
    left: 0;
    bottom: 2px;
    width: 16px;
    height: 16px;
    padding: 0;
    border: 1px solid var(--border);
    background: var(--bg-card);
    border-radius: 2px;
    font-size: 10px;
    font-weight: 600;
    line-height: 1;
    color: var(--text);
    cursor: pointer;
    opacity: 0;
    z-index: 9;
  }
  .branch-sel:hover {
    border-color: var(--accent);
  }
  .par-row:hover .branch-sel,
  .par-row.sel .branch-sel,
  .branch-sel:focus-visible {
    opacity: 1;
  }
  .branch-sel:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .btn.tiny.rm {
    align-self: center;
  }
  .seg.mergeout {
    width: 16px;
  }
  .par.inline {
    align-self: center;
  }
  .add-branch {
    align-self: flex-start;
    margin: 2px 0 0 20px;
    font-size: 9px;
    font-family: var(--font-mono);
    border: 1px dashed var(--border);
    background: var(--bg-card-2);
    color: var(--text-muted);
    border-radius: 2px;
    padding: 1px 6px;
    cursor: pointer;
    line-height: 1.4;
  }
  .add-branch:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  /* Parallel coils — stacked under each other (TIA multi-output) */
  .coil-stack {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    flex-shrink: 0;
    padding: 2px 0;
    min-width: 88px;
  }
  .coil-vbus {
    position: absolute;
    left: 0;
    top: 20px;
    bottom: 20px;
    width: 2px;
    background: var(--wire);
    z-index: 0;
  }
  .coil-vbus.hot {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 40%, transparent);
  }
  .coil-row {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    min-height: 72px;
  }
  .coil-gap {
    height: 0;
  }
  .seg.coil-in {
    width: 16px;
  }
</style>
