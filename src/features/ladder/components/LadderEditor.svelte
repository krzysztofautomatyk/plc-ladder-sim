<script lang="ts">
  import { onMount } from "svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import type { Address, LadderElement } from "../../../shared/lib/types";
  import { readMemoryBit, readMemoryValue } from "../lib/memoryRead";
  import { kindForKey } from "../lib/shortcuts";
  import { fieldsOf } from "../lib/elementFields";
  import { nextCell, type ArrowDir } from "../lib/cellNav";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { elementMenu, networkMenu } from "../lib/ladderMenus";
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
  import WhyPanel from "./WhyPanel.svelte";
  import ContextMenu, { type MenuRequest } from "../../../shared/components/ContextMenu.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { isMod, isTyping } from "../../../shared/lib/keys";
  import { onlyAllowed } from "../../../shared/lib/onlyAllowed";
  import { VERSION_RULE } from "../../../shared/lib/typingRules";

  let callsOpen = $state(false);
  let zoomPct = $state(100);
  /** Comes back when the version is left empty. */
  let versionBefore = "1.0.0";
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

  const issueText = $derived(
    ladder.issues.length
      ? `Błędy w programie: ${ladder.issues.length}. Kliknij, aby przejść do następnego.`
      : "",
  );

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

  // ── Keyboard ───────────────────────────────────────────────────────────────

  const ARROWS: Record<string, ArrowDir> = {
    ArrowLeft: "left",
    ArrowRight: "right",
    ArrowUp: "up",
    ArrowDown: "down",
  };
  const COMMANDS: Record<string, () => void> = {
    c: () => ladder.copy(),
    x: () => ladder.cut(),
    v: () => ladder.paste(),
    d: () => ladder.duplicate(),
    a: () => ladder.selectAll(),
  };

  /** Keys belong to the diagram unless another part of the window has the focus. */
  function keysAreOurs(target: EventTarget | null): boolean {
    if (plc.view !== "ladder" || isTyping(target)) return false;
    if (document.querySelector('[aria-modal="true"], [role="menu"]')) return false;
    return !(target as HTMLElement | null)?.closest?.(".nav-panel, .watch-dock, .watch-floating");
  }

  const cells = () =>
    [...document.querySelectorAll<HTMLElement>(".editor-canvas [data-element-id]")];

  function goTo(dir: ArrowDir) {
    const all = cells();
    const inNetwork = (c: HTMLElement) =>
      c.closest<HTMLElement>("[data-rung-id]")?.dataset.rungId === plc.selectedRungId;
    const from = ladder.selection.at(-1);
    const id = from
      ? nextCell(
          all.map((c) => {
            const { left, top, right, bottom } = c.getBoundingClientRect();
            return { id: c.dataset.elementId!, left, top, right, bottom };
          }),
          from,
          dir,
        )
      : (all.find(inNetwork) ?? all[0])?.dataset.elementId;
    if (!id) return;
    ladder.select(id);
    const cell = all.find((c) => c.dataset.elementId === id)!;
    cell.focus({ preventScroll: true });
    cell.scrollIntoView({ block: "nearest", inline: "nearest" });
  }

  /** Time of the last clipboard key, to know a DOM event that repeats it. */
  let clipKeyAt = 0;

  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || !keysAreOurs(e.target)) return;
    const letter = e.key.toLowerCase();
    if (e.metaKey || e.ctrlKey) {
      // Win/Super, Control on a Mac and AltGr are not the command modifier.
      if (!isMod(e)) return;
      if (e.shiftKey && !e.altKey && letter === "d") {
        e.preventDefault();
        ladder.openDialog("copies");
        return;
      }
      const command = COMMANDS[letter];
      if (!command || e.altKey || e.shiftKey) return;
      if (mode === "simulation" && letter !== "c" && letter !== "a") return;
      // Marked text, e.g. of a message, is copied as text.
      if (letter === "c" && window.getSelection()?.toString()) return;
      e.preventDefault();
      clipKeyAt = e.timeStamp;
      command();
      return;
    }
    if (e.key === "Escape") {
      if (ladder.why) ladder.closeWhy();
      else ladder.clear();
      return;
    }
    const dir = ARROWS[e.key];
    if (dir) {
      e.preventDefault();
      if (e.altKey) ladder.move(dir);
      else goTo(dir);
      return;
    }
    if ((letter === "a" && !e.altKey) || e.key === "?") {
      e.preventDefault();
      // In the simulation a click forces a value, so the element with the focus counts.
      const cell = (e.target as HTMLElement).closest<HTMLElement>("[data-element-id]");
      if (mode === "simulation" && cell) ladder.select(cell.dataset.elementId!);
      if (letter === "a") ladder.addToWatch();
      else ladder.askWhy();
      return;
    }
    if (mode === "simulation" || e.altKey) return;
    const one = ladder.selection.length === 1 ? ladder.element(ladder.selection[0]!) : null;
    if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      ladder.remove();
    } else if (e.key === "F2" && one) {
      e.preventDefault();
      const field = fieldsOf(one.type)[0];
      if (field) ladder.startInline(one.id, field.key);
    } else if (e.key === "Enter" && one && e.target === document.body) {
      e.preventDefault();
      ladder.openProperties(one.id);
    } else if (letter === "n") {
      e.preventDefault();
      ladder.addNetwork("below");
    } else if (letter === "g") {
      e.preventDefault();
      ladder.openDialog("templates");
    } else {
      const kind = kindForKey(e.key);
      if (!kind) return;
      e.preventDefault();
      ladder.insert(kind);
    }
  }

  /** The Edit menu of the desktop window sends these without a key press. */
  function onClipboard(e: ClipboardEvent, command: () => void) {
    if (e.timeStamp - clipKeyAt < 300 || !keysAreOurs(e.target)) return;
    if (window.getSelection()?.toString()) return;
    if (mode === "simulation" && e.type !== "copy") return;
    e.preventDefault();
    command();
  }

  /** Text is marked with the mouse; without it, it is Select All of the Edit menu. */
  let mouseDown = false;
  function onSelectStart(e: Event) {
    if (mouseDown || !keysAreOurs(document.activeElement)) return;
    e.preventDefault();
    ladder.selectAll();
  }

  // ── Menu ───────────────────────────────────────────────────────────────────

  let menu = $state.raw<MenuRequest | null>(null);

  function openNetworkMenu(rungId: string, x: number, y: number) {
    if (!ladder.networks.includes(rungId)) ladder.selectNetwork(rungId);
    menu = { x, y, label: "Polecenia sieci", sections: networkMenu(rungId) };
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
      menu = { x, y, label: "Polecenia elementu", sections: elementMenu(id) };
    } else if (rungId) openNetworkMenu(rungId, x, y);
  }
</script>

<svelte:window
  onkeydown={onKey}
  oncopy={(e) => onClipboard(e, COMMANDS.c!)}
  oncut={(e) => onClipboard(e, COMMANDS.x!)}
  onpaste={(e) => onClipboard(e, COMMANDS.v!)}
  onmousedown={() => (mouseDown = true)}
  onmouseup={() => (mouseDown = false)}
/>
<svelte:document onselectstart={onSelectStart} />

<div class="editor-root">
  <div class="editor-toolbar">
    <div class="block-title">
      <span class="prog-ico"><Icon name="layers" size={14} /></span>
      <span class="prog-name">{plc.program.name}</span>
      <span class="lang">LAD</span>
      <span class="hint">Sieci: {plc.program.rungs.length}</span>
    </div>
    <!-- Buttons that come and go stay left, so that the rest does not move. -->
    {#if issueText}
      <button
        type="button"
        class="tia-btn issues"
        title={issueText}
        aria-label={issueText}
        onclick={() => ladder.showNextIssue()}
      >
        <Icon name="warning" size={14} /> Błędy: {ladder.issues.length}
      </button>
    {/if}
    {#if plc.forces.length > 0}
      <button
        type="button"
        class="tia-btn force-release"
        title="Zwolnij wszystkie aktywne wymuszenia procesowe"
        onclick={() => void plc.releaseAllForces()}
        >⏏ Zwolnij wymuszenia ({plc.forces.length})</button
      >
    {/if}
    <div class="mode-switch" role="group" aria-label="Tryb programu">
      <button
        type="button"
        class:active={mode === "edit"}
        aria-pressed={mode === "edit"}
        title="Edycja programu"
        onclick={() => setMode("edit")}>✎ Edycja</button
      >
      <button
        type="button"
        class:active={mode === "simulation"}
        aria-pressed={mode === "simulation"}
        title="Symulacja: program tylko do odczytu; klikaj cewki, bity i bloki, aby wymuszać wartości"
        onclick={() => setMode("simulation")}>▶ Symulacja</button
      >
    </div>
    <label class="ver-wrap" title="Wersja programu">
      <span>v</span>
      <input
        class="ver"
        bind:value={plc.program.version}
        use:onlyAllowed={VERSION_RULE}
        onfocus={(e) => (versionBefore = e.currentTarget.value)}
        onblur={() => (plc.program.version = plc.program.version.replace(/\.+$/, "") || versionBefore)}
        aria-label="Wersja programu"
        disabled={mode === "simulation"}
      />
    </label>
    <div class="zoom-ctl" role="group" aria-label="Powiększenie">
      <button type="button" class="zoom-btn" title="Pomniejsz" aria-label="Pomniejsz" disabled={zoomPct <= 50} onclick={() => zoomBy(-10)}>−</button>
      <button type="button" class="zoom-val" title="Powiększenie 100%" aria-label="Powiększenie 100%" onclick={() => (zoomPct = 100)}>{zoomPct}%</button>
      <button type="button" class="zoom-btn" title="Powiększ" aria-label="Powiększ" disabled={zoomPct >= 200} onclick={() => zoomBy(10)}>+</button>
    </div>
    <button
      type="button"
      class="tia-btn"
      class:tia-btn-primary={!!ladder.why}
      title="Pokazuje, co blokuje zaznaczoną cewkę lub inny element (klawisz ?)"
      aria-pressed={!!ladder.why}
      onclick={() => (ladder.why ? ladder.closeWhy() : ladder.askWhy())}
    >
      <Icon name="help" size={14} /> Dlaczego?
    </button>
    <button type="button" class="tia-btn" onclick={() => (callsOpen = true)} title="Programy wywoływane przez ten program">
      <Icon name="layers" size={14} /> Wywołania{plc.activeProgram.calls.length ? ` (${plc.activeProgram.calls.length})` : ""}
    </button>
  </div>

  {#if mode === "edit"}
    <LadderInsertToolbar />
  {:else}
    <div class="sim-bar">
      <span class="sim-dot"></span>
      <strong>Symulacja</strong>
      <span class="sim-help">
        Program tylko do odczytu · kliknij cewkę lub bit, aby wymusić 0/1 · kliknij blok, timer
        lub rejestr, aby zmienić wartość · <b>F</b> = zwolnij wymuszenie · <b>A</b> lub przeciągnięcie
        = dodaj do Watch · <b>?</b> = dlaczego nie działa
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
      <div class="empty">
        <div class="empty-card">
          <span class="empty-ico"><Icon name="layers" size={24} /></span>
          <h3>Pusty program</h3>
          {#if mode === "edit"}
            <p>Dodaj sieć, a potem wstawiaj styki, cewki, timery i bloki z paska powyżej albo klawiszami 1–8.</p>
            <div class="empty-actions">
              <button type="button" class="tia-btn tia-btn-primary" onclick={() => ladder.addNetwork()}>
                <Icon name="plus" size={14} /> Dodaj sieć
              </button>
              <button type="button" class="tia-btn" onclick={() => ladder.openDialog("templates")}>
                Gotowe sieci…
              </button>
            </div>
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
      <div class="canvas-end">— koniec programu {plc.program.name} —</div>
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
  .editor-toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    z-index: 5;
    flex-wrap: wrap;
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
  .issues {
    color: var(--red-text);
    border-color: var(--red);
    background: var(--red-soft);
    white-space: nowrap;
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
  .empty-actions {
    display: flex;
    gap: 8px;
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
