<script lang="ts">
  import { plc } from "../../../shared/stores/plc.svelte";
  import type { Address, LadderElement } from "../../../shared/lib/types";
  import { readMemoryBit, readMemoryValue } from "../lib/memoryRead";
  import { kindForKey } from "../lib/shortcuts";
  import type { MoveDir } from "../lib/ladderMove";
  import {
    elementForceMatches,
    forceTarget,
    quickBitField,
    simulationFields,
    type SimulationField,
  } from "../lib/simulation";
  import RungView from "./LadderNetwork.svelte";
  import LadderInsertToolbar from "./LadderInsertToolbar.svelte";
  import ProgramCallsDialog from "./ProgramCallsDialog.svelte";
  import SimulationDialog from "./SimulationDialog.svelte";
  import Icon from "../../../shared/components/Icon.svelte";

  let callsOpen = $state(false);
  let zoomPct = $state(100);
  let mode = $state<"edit" | "simulation">("edit");
  let simDialog = $state<LadderElement | null>(null);

  function setMode(next: "edit" | "simulation") {
    if (mode === next) return;
    mode = next;
    plc.closeElementEditor();
    simDialog = null;
    plc.message =
      next === "simulation"
        ? "Tryb symulacji: kliknij cewkę, bit lub blok, aby wymusić wartość"
        : "Tryb edycji programu";
  }

  async function toggleSimulationField(field: SimulationField) {
    const target = forceTarget(field.address);
    const current = readMemoryValue(plc.memory, field.address) !== 0;
    await plc.setForce(target.area, target.index, current ? 0 : 1, target.bit);
  }

  function simulateElement(el: LadderElement) {
    const quick = quickBitField(el);
    if (quick) {
      void toggleSimulationField(quick);
      return;
    }
    if (simulationFields(el).length === 0) return;
    simDialog = el;
  }

  async function releaseElementForce(el: LadderElement) {
    for (const force of elementForceMatches(el, plc.forces)) {
      await plc.releaseForce(force.area, force.index, force.bit ?? null);
    }
  }

  // Search usage asks the editor to reveal a network; wait for the DOM update
  // after a program switch, then scroll it to the middle of the canvas.
  $effect(() => {
    const req = plc.rungFocusRequest;
    if (!req || typeof window === "undefined") return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let flashed: HTMLElement | null = null;
    const frame = requestAnimationFrame(() => {
      const canvas = document.querySelector<HTMLElement>(".editor-canvas");
      if (!canvas) return;
      const net = Array.from(
        canvas.querySelectorAll<HTMLElement>("[data-rung-id]"),
      ).find((el) => el.dataset.rungId === req.rungId);
      if (!net) return;
      net.scrollIntoView({ block: "center", behavior: "smooth" });
      if (!req.elementId) return;
      flashed =
        Array.from(net.querySelectorAll<HTMLElement>("[data-element-id]")).find(
          (el) => el.dataset.elementId === req.elementId,
        ) ?? null;
      if (!flashed) return;
      flashed.classList.add("usage-flash");
      timer = setTimeout(() => flashed?.classList.remove("usage-flash"), 2400);
    });
    return () => {
      cancelAnimationFrame(frame);
      if (timer) clearTimeout(timer);
      flashed?.classList.remove("usage-flash");
    };
  });

  function zoomBy(delta: number) {
    zoomPct = Math.max(50, Math.min(200, zoomPct + delta));
  }

  function isEnergized(addr: Address): boolean {
    return readMemoryBit(plc.memory, addr);
  }

  function onKey(e: KeyboardEvent) {
    if (mode === "simulation") return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (plc.view !== "ladder") return;
    const t = e.target as HTMLElement | null;
    if (t) {
      const tag = t.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || t.isContentEditable)
        return;
    }
    const kind = kindForKey(e.key);
    if (kind) {
      e.preventDefault();
      plc.insertInstruction(kind);
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="editor-root">
  <div class="editor-toolbar">
    <div class="block-title">
      <span class="prog-ico"><Icon name="layers" size={14} /></span>
      <span class="prog-name">{plc.program.name}</span>
      <span class="lang">LAD</span>
      <span class="hint">{plc.program.rungs.length} networks</span>
    </div>
    <div class="mode-switch" role="group" aria-label="Tryb programu">
      <button
        type="button"
        class:active={mode === "edit"}
        aria-pressed={mode === "edit"}
        title="Edycja programu — kliknięcie elementu otwiera właściwości"
        onclick={() => setMode("edit")}>✎ Edycja</button
      >
      <button
        type="button"
        class:active={mode === "simulation"}
        aria-pressed={mode === "simulation"}
        title="Symulacja — program tylko do odczytu; klikaj cewki, bity i bloki, aby wymuszać wartości"
        onclick={() => setMode("simulation")}>▶ Symulacja</button
      >
    </div>
    {#if plc.forces.length > 0}
      <button
        type="button"
        class="tia-btn force-release"
        title="Zwolnij wszystkie aktywne wymuszenia procesowe"
        onclick={() => void plc.releaseAllForces()}
        >⏏ Zwolnij wymuszenia ({plc.forces.length})</button
      >
    {/if}
    <label class="ver-wrap" title="Program version">
      <span>v</span>
      <input
        class="ver"
        bind:value={plc.program.version}
        title="Version"
        disabled={mode === "simulation"}
      />
    </label>
    <div class="zoom-ctl" role="group" aria-label="Editor zoom">
      <button type="button" class="zoom-btn" title="Zoom out" aria-label="Zoom out" disabled={zoomPct <= 50} onclick={() => zoomBy(-10)}>−</button>
      <button type="button" class="zoom-val" title="Reset zoom" aria-label="Reset zoom" onclick={() => (zoomPct = 100)}>{zoomPct}%</button>
      <button type="button" class="zoom-btn" title="Zoom in" aria-label="Zoom in" disabled={zoomPct >= 200} onclick={() => zoomBy(10)}>+</button>
    </div>
    {#if mode === "edit"}
      <button type="button" class="tia-btn" onclick={() => plc.addRung()}>
        <Icon name="plus" size={14} /> Network
      </button>
    {/if}
    <button type="button" class="tia-btn" onclick={() => (callsOpen = true)} title="Programs called by this program">
      <Icon name="layers" size={14} /> Calls{plc.activeProgram.calls.length ? ` (${plc.activeProgram.calls.length})` : ""}
    </button>
  </div>

  {#if mode === "edit"}
    <LadderInsertToolbar
      onInsert={(k) => plc.insertInstruction(k)}
      onInsertParallel={() => plc.addParallelBlock()}
      onAddNetwork={() => plc.addRung()}
      onDeleteNetwork={() => plc.deleteSelectedNetwork()}
    />
  {:else}
    <div class="sim-bar">
      <span class="sim-dot"></span>
      <strong>Symulacja</strong>
      <span class="sim-help">
        Program tylko do odczytu · kliknij cewkę lub bit, aby wymusić 0/1 · kliknij blok, timer
        lub rejestr, aby zmienić wartość · <b>F</b> = zwolnij wymuszenie
      </span>
    </div>
  {/if}

  <div class="editor-canvas" style="zoom:{zoomPct / 100}">
    {#if plc.program.rungs.length === 0}
      <div class="empty">
        <div class="empty-card">
          <span class="empty-ico"><Icon name="layers" size={24} /></span>
          <h3>Empty program</h3>
          {#if mode === "edit"}
            <p>Add a network and insert contacts, coils, timers and function blocks from the toolbar above (or use keyboard shortcuts 1–8).</p>
            <button type="button" class="tia-btn tia-btn-primary" onclick={() => plc.addRung()}>
              <Icon name="plus" size={14} /> Add network
            </button>
          {:else}
            <p>Brak sieci do symulacji. Przełącz na <strong>Edycję</strong>, aby dodać program.</p>
          {/if}
        </div>
      </div>
    {:else}
      {#each plc.program.rungs as rung, i (rung.id)}
        <RungView
          {rung}
          networkNo={i + 1}
          selected={plc.selectedRungId === rung.id}
          selectedBranch={plc.selectedRungId === rung.id ? plc.selectedBranch : null}
          selectedParallel={plc.selectedRungId === rung.id ? plc.selectedParallel : null}
          active={plc.isRungActive(rung.id)}
          isElementActive={(id) => plc.isActive(id)}
          isEnergized={isEnergized}
          labelFor={(id, el) => (el ? plc.labelForElement(el) : plc.labelFor(id))}
          online={plc.status?.run_state === "run" || plc.status?.running === true}
          error={plc.compileError?.rungIds.includes(rung.id) ? plc.compileError.text : ""}
          simulation={mode === "simulation"}
          forces={plc.forces}
          onSimulateElement={simulateElement}
          onReleaseElementForce={(el) => void releaseElementForce(el)}
          onDropParallel={(draggedId, targetId) =>
            plc.moveElementParallel(rung.id, draggedId, targetId)}
          onSelect={() => plc.selectRung(rung.id)}
          onSelectBranch={(bi) => plc.selectBranch(rung.id, bi)}
          onSelectParallelBranch={(gid, bi) => plc.selectParallelBranch(rung.id, gid, bi)}
          onAddParallelBranch={(gid) => plc.addBranchToParallel(rung.id, gid)}
          onRemoveParallelBranch={(gid, bi) => plc.removeParallelBranch(rung.id, gid, bi)}
          onRemoveParallelGroup={(gid) => plc.removeParallelGroup(rung.id, gid)}
          onRemove={() => plc.removeRung(rung.id)}
          onComment={(c) => plc.updateRungComment(rung.id, c)}
          onAddKind={(k) => plc.addElement(rung.id, k)}
          onRemoveElement={(id) => plc.removeElement(rung.id, id)}
          onMove={(id, dir: MoveDir) => plc.moveInRung(rung.id, id, dir)}
          canMove={(id, dir: MoveDir) => plc.canMoveInRung(rung.id, id, dir)}
          onChangeElement={(el) => plc.updateElement(rung.id, el)}
          onAddOrBranch={() => plc.addOrBranch(rung.id)}
          onRemoveOrBranch={(bi) => plc.removeOrBranch(rung.id, bi)}
          onAddToOrBranch={(bi, k) => plc.addToOrBranch(rung.id, bi, k)}
          onRemoveFromOrBranch={(bi, id) => plc.removeFromOrBranch(rung.id, bi, id)}
          onChangeOrElement={(bi, el) => plc.updateOrElement(rung.id, bi, el)}
          onEditElement={(el: LadderElement, orBranch: number | null) =>
            plc.openElementEditor(rung.id, el, orBranch)}
        />
      {/each}
      <div class="canvas-end">— end of {plc.program.name} —</div>
    {/if}
  </div>
</div>

{#if callsOpen}
  <ProgramCallsDialog programId={plc.activeProgram.id} onClose={() => (callsOpen = false)} />
{/if}

{#if simDialog}
  <SimulationDialog element={simDialog} onClose={() => (simDialog = null)} />
{/if}

<style>
  .editor-root {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-editor);
    overflow: hidden;
  }
  .editor-toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    z-index: 5;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .editor-toolbar::-webkit-scrollbar {
    display: none;
  }
  .block-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    min-width: 0;
    margin-right: auto;
  }
  .prog-ico {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--accent-text);
    flex-shrink: 0;
  }
  .prog-name {
    font-weight: 700;
    color: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lang {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.04em;
    color: var(--accent-text);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    background: var(--accent-soft);
    padding: 1px 5px;
    border-radius: 4px;
    flex-shrink: 0;
  }
  .ver-wrap {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 10px;
    color: var(--text-faint);
    flex-shrink: 0;
  }
  .ver {
    width: 58px;
    min-height: 26px;
    padding: 2px 5px;
    font-family: var(--font-mono);
    font-size: 10.5px;
    text-align: center;
  }
  .hint {
    font-size: 10.5px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .mode-switch {
    display: inline-flex;
    align-items: center;
    height: 26px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    overflow: hidden;
    flex-shrink: 0;
  }
  .mode-switch button {
    border: none;
    background: transparent;
    color: var(--text-muted);
    height: 100%;
    padding: 0 9px;
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
  }
  .mode-switch button + button {
    border-left: 1px solid var(--border-subtle);
  }
  .mode-switch button:hover {
    color: var(--text-strong);
    background: var(--bg-hover);
  }
  .mode-switch button.active {
    background: var(--accent);
    color: var(--accent-contrast);
  }
  .mode-switch button.active:hover {
    background: var(--accent-hover);
    color: var(--accent-contrast);
  }
  .force-release {
    color: var(--amber-text);
    border-color: var(--amber);
    background: var(--amber-soft);
    white-space: nowrap;
  }
  .sim-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 10px;
    min-height: 34px;
    background: var(--amber-soft);
    border-bottom: 1px solid var(--amber);
    color: var(--text);
    font-size: 11px;
    flex-shrink: 0;
    overflow: hidden;
  }
  .sim-bar strong {
    color: var(--amber-text);
    flex-shrink: 0;
  }
  .sim-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--amber);
    flex-shrink: 0;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--amber) 22%, transparent);
  }
  .sim-help {
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .zoom-ctl {
    display: inline-flex;
    align-items: center;
    height: 26px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    overflow: hidden;
    flex-shrink: 0;
  }
  .zoom-btn,
  .zoom-val {
    border: none;
    background: transparent;
    color: var(--text);
    height: 100%;
    padding: 0 7px;
    font-size: 11px;
    font-family: var(--font-mono);
    font-weight: 600;
  }
  .zoom-btn:hover:not(:disabled),
  .zoom-val:hover {
    background: var(--bg-hover);
    color: var(--accent-text);
  }
  .zoom-val {
    min-width: 42px;
    border-left: 1px solid var(--border-subtle);
    border-right: 1px solid var(--border-subtle);
    color: var(--text-muted);
  }
  .editor-canvas {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding: 10px 12px 24px;
    background-color: var(--bg-editor);
    background-image: radial-gradient(var(--canvas-dot) 1px, transparent 1px);
    background-size: 16px 16px;
  }
  :global(.editor-canvas .cell.usage-flash) {
    animation: usage-flash 0.9s ease-in-out 2;
    border-radius: 4px;
  }
  @keyframes usage-flash {
    0%,
    100% {
      box-shadow: 0 0 0 0 transparent;
    }
    50% {
      box-shadow: 0 0 0 4px color-mix(in srgb, var(--amber) 75%, transparent);
    }
  }
  .canvas-end {
    text-align: center;
    font-size: 10.5px;
    color: var(--text-faint);
    padding: 10px;
  }
  .empty {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 260px;
  }
  .empty-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 24px 30px;
    text-align: center;
    max-width: 380px;
    box-shadow: var(--shadow-sm);
  }
  .empty-ico {
    display: inline-grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent-text);
    margin-bottom: 4px;
  }
  .empty-card h3 {
    margin: 0;
    font-size: 14px;
    color: var(--text-strong);
  }
  .empty-card p {
    margin: 2px 0 12px;
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.45;
  }
</style>
