<script lang="ts">
  import { t } from "../../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import type { Address, LadderElement } from "../../../shared/types";
  import { readMemoryBit, readMemoryValue } from "../../../shared/ladder/memoryRead";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { elementMenu, networkMenu } from "../lib/ladderMenus";
  import {
    elementForceMatches,
    forceTarget,
    quickBitField,
    simulationFields,
    type SimulationField,
  } from "../../../shared/ladder/simulation";
  import { editorKeys } from "../lib/editorKeys";
  import EditorToolbar from "./EditorToolbar.svelte";
  import EmptyProgram from "./EmptyProgram.svelte";
  import RungView from "./LadderNetwork.svelte";
  import LadderInsertToolbar from "./LadderInsertToolbar.svelte";
  import ProgramCallsDialog from "./ProgramCallsDialog.svelte";
  import SimulationDialog from "./SimulationDialog.svelte";
  import WhyPanel from "./WhyPanel.svelte";
  import ContextMenu from "../../../shared/components/ContextMenu.svelte";
  import type { MenuRequest } from "../../../shared/components/menu";
  import { isTyping } from "../../../shared/lib/keys";

  let callsOpen = $state(false);
  let zoomPct = $state(100);
  let mode = $state<"edit" | "simulation">("edit");
  let simDialog = $state<LadderElement | null>(null);

  // Leaving the editor also leaves the simulation mode.
  onMount(() => {
    ladder.readOnly = false;
    return () => {
      ladder.readOnly = false;
      ladder.inline = null;
      ladder.closeWhy();
    };
  });

  function setMode(next: "edit" | "simulation") {
    if (mode === next) return;
    mode = next;
    ladder.readOnly = next === "simulation";
    ladder.inline = null;
    ladder.clear();
    plc.closeElementEditor();
    simDialog = null;
    plc.message =
      next === "simulation"
        ? t("Tryb symulacji: kliknij cewkę, bit lub blok, aby wymusić wartość")
        : t("Tryb edycji programu");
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

  function isEnergized(addr: Address): boolean {
    return readMemoryBit(plc.memory, addr);
  }

  // ── Menu ───────────────────────────────────────────────────────────────────

  let menu = $state.raw<MenuRequest | null>(null);

  function openNetworkMenu(rungId: string, x: number, y: number) {
    if (!ladder.networks.includes(rungId)) ladder.selectNetwork(rungId);
    menu = { x, y, label: t("Polecenia sieci"), sections: networkMenu(rungId) };
  }

  function onContextMenu(e: MouseEvent) {
    const at = e.target as HTMLElement;
    if (isTyping(at)) return;
    e.preventDefault();
    const id = at.closest<HTMLElement>("[data-element-id]")?.dataset.elementId;
    const rungId = at.closest<HTMLElement>("[data-rung-id]")?.dataset.rungId;
    // From the keyboard there is no pointer: open the menu at the element.
    const box = at.getBoundingClientRect();
    const x = e.clientX || box.left + 20;
    const y = e.clientY || box.top + 50;
    if (id) {
      if (!ladder.selected.has(id)) ladder.select(id);
      menu = { x, y, label: t("Polecenia elementu"), sections: elementMenu(id) };
    } else if (rungId) openNetworkMenu(rungId, x, y);
  }
</script>

<svelte:window
  onkeydown={editorKeys.onKey}
  oncopy={editorKeys.onCopy}
  oncut={editorKeys.onCut}
  onpaste={editorKeys.onPaste}
  onmousedown={() => editorKeys.onMouse(true)}
  onmouseup={() => editorKeys.onMouse(false)}
/>
<svelte:document onselectstart={editorKeys.onSelectStart} />

<div class="editor-root">
  <EditorToolbar {mode} {setMode} bind:zoomPct oncalls={() => (callsOpen = true)} />

  {#if mode === "edit"}
    <LadderInsertToolbar />
  {:else}
    <div class="sim-bar">
      <span class="sim-dot"></span>
      <strong>{t("Symulacja")}</strong>
      <span class="sim-help">
        {t("Program tylko do odczytu · kliknij cewkę lub bit, aby wymusić 0/1 · kliknij blok, timer lub rejestr, aby zmienić wartość ·")} <b>F</b> {t("= zwolnij wymuszenie ·")} <b>A</b> {t("lub przeciągnięcie = dodaj do Watch ·")} <b>?</b> {t("= dlaczego nie działa")}
      </span>
    </div>
  {/if}

  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Escape clears the selection too) -->
  <div
    class="editor-canvas"
    style="zoom:{zoomPct / 100}"
    oncontextmenu={onContextMenu}
    onclick={(e) => {
      if (e.target === e.currentTarget) ladder.clear();
    }}
  >
    {#if plc.program.rungs.length === 0}
      <EmptyProgram editable={mode === "edit"} />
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
          issues={ladder.issueTexts}
          editable={mode === "edit"}
          simulation={mode === "simulation"}
          forces={plc.forces}
          onSimulateElement={simulateElement}
          onReleaseElementForce={(el) => void releaseElementForce(el)}
          onComment={(c) => plc.updateRungComment(rung.id, c)}
          onMenu={(button) => {
            const box = button.getBoundingClientRect();
            openNetworkMenu(rung.id, box.left, box.bottom + 4);
          }}
        />
      {/each}
      <div class="canvas-end">{t("— koniec programu {0} —", plc.program.name)}</div>
    {/if}
  </div>
  {#if ladder.why}<WhyPanel answer={ladder.why} />{/if}
</div>

{#if ladder.drag}
  <div class="ghost" style="left:{ladder.dragAt.x + 14}px; top:{ladder.dragAt.y + 12}px" aria-hidden="true">
    {ladder.copying && !ladder.drag.kind ? "＋ " : ""}{ladder.drag.label}
  </div>
{/if}

{#if menu}
  {#key menu}
    <ContextMenu {...menu} onClose={() => (menu = null)} />
  {/key}
{/if}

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
  .ghost {
    position: fixed;
    z-index: 900;
    padding: 4px 9px;
    border: 1px solid var(--green);
    border-radius: 6px;
    background: var(--bg-card);
    box-shadow: var(--shadow-md);
    color: var(--text-strong);
    font-size: 11.5px;
    font-weight: 700;
    white-space: nowrap;
    pointer-events: none;
  }
  :global(body.lad-dragging),
  :global(body.lad-dragging *) {
    cursor: grabbing !important;
    user-select: none;
    -webkit-user-select: none;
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
</style>
