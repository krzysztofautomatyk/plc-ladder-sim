<script lang="ts">
  /**
   * Simulation popup for a ladder block: shows every operated address with its
   * live value and lets the user force/release it without editing the program.
   */
  import type { LadderElement } from "../../../shared/lib/types";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { formatAddress } from "../lib/addressFormat";
  import { readMemoryValue } from "../lib/memoryRead";
  import {
    fieldIsBitLike,
    forceForAddress,
    forceTarget,
    simulationFields,
    type SimulationField,
  } from "../lib/simulation";
  import { getRegistryEntry } from "../elements";

  let { element, onClose }: { element: LadderElement; onClose: () => void } = $props();

  let drafts = $state<Record<string, string>>({});
  let error = $state("");

  const fields = $derived(simulationFields(element));
  const forces = $derived(plc.forces);
  const title = $derived(getRegistryEntry(element.type).def.label);
  const subtitle = $derived.by(() => {
    if ("timer_index" in element && "preset_ms" in element) {
      return `T${element.timer_index} · PT ${element.preset_ms} ms`;
    }
    if ("counter_index" in element && "preset" in element) {
      return `C${element.counter_index} · PV ${element.preset}`;
    }
    return "";
  });

  function symbolFor(field: SimulationField) {
    return plc.symbols.find(
      (s) => s.area === field.address.area && s.index === field.address.index,
    );
  }

  async function applyWord(field: SimulationField) {
    const value = Number((drafts[field.key] ?? "").trim());
    if (!Number.isInteger(value) || value < 0 || value > 65535) {
      error = "Podaj liczbę całkowitą 0…65535";
      return;
    }
    error = "";
    const target = forceTarget(field.address);
    const ok = await plc.setForce(target.area, target.index, value, target.bit);
    if (ok) {
      drafts = { ...drafts, [field.key]: String(value) };
    }
  }

  async function toggleField(field: SimulationField) {
    const current = forceForAddress(forces, field.address)?.value ??
      readMemoryValue(plc.memory, field.address);
    const target = forceTarget(field.address);
    error = "";
    await plc.setForce(target.area, target.index, current ? 0 : 1, target.bit);
  }

  async function releaseField(field: SimulationField) {
    const found = forceForAddress(forces, field.address);
    if (!found) return;
    await plc.releaseForce(found.area, found.index, found.bit ?? null);
    const next = { ...drafts };
    delete next[field.key];
    drafts = next;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<div
  class="sim-backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && onClose()}
>
  <div class="sim-dlg" role="dialog" aria-modal="true" aria-labelledby="sim-dlg-title">
    <header class="sim-head">
      <div>
        <h3 id="sim-dlg-title">Symulacja — {title}</h3>
        {#if subtitle}<span class="sim-sub">{subtitle}</span>{/if}
      </div>
      <button type="button" class="sim-x" aria-label="Zamknij" onclick={onClose}>×</button>
    </header>

    <div class="sim-body">
      {#each fields as field (field.key)}
        {@const forced = forceForAddress(forces, field.address)}
        {@const live = readMemoryValue(plc.memory, field.address)}
        {@const shown = forced ? forced.value : live}
        {@const bitLike = fieldIsBitLike(field)}
        {@const sym = symbolFor(field)}
        <div class="sim-row" class:forced={!!forced}>
          <div class="sim-info">
            <span class="sim-lbl">{field.label}</span>
            <span class="sim-addr">{formatAddress(field.address)}</span>
            {#if sym?.name}<span class="sim-sym">{sym.name}</span>{/if}
            <span class="sim-live">live: {shown}</span>
            {#if forced}<span class="sim-flag">F = {forced.value}</span>{/if}
          </div>
          <div class="sim-edit">
            {#if bitLike}
              <button
                type="button"
                class="sim-bit"
                class:on={shown !== 0}
                title="Kliknij, aby wymusić przeciwną wartość"
                onclick={() => void toggleField(field)}
                >{shown ? "1" : "0"}</button
              >
            {:else}
              <input
                class="sim-input"
                type="text"
                inputmode="numeric"
                aria-label={`Wartość ${formatAddress(field.address)}`}
                value={drafts[field.key] ?? String(shown)}
                oninput={(e) => (drafts = { ...drafts, [field.key]: e.currentTarget.value })}
                onkeydown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void applyWord(field);
                  }
                }}
              />
              <button type="button" class="sim-btn primary" onclick={() => void applyWord(field)}
                >Wymuś</button
              >
            {/if}
            {#if forced}
              <button type="button" class="sim-btn" onclick={() => void releaseField(field)}
                >Zwolnij</button
              >
            {/if}
          </div>
        </div>
      {/each}
      {#if error}<p class="sim-error" role="alert">{error}</p>{/if}
      {#if "timer_index" in element || "counter_index" in element}
        <p class="sim-note">
          W symulacji możesz wymusić ET/Q (TV/T) lub CV/Q (CV/C) oraz adresy wyjść.
          Preset PT/PV zmienisz w trybie edycji.
        </p>
      {/if}
    </div>

    <footer class="sim-foot">
      {#if forces.length > 0}
        <button type="button" class="sim-btn" onclick={() => void plc.releaseAllForces()}
          >Zwolnij wszystkie ({forces.length})</button
        >
      {/if}
      <button type="button" class="sim-btn primary" onclick={onClose}>Zamknij</button>
    </footer>
  </div>
</div>

<style>
  .sim-backdrop {
    position: fixed;
    inset: 0;
    z-index: 99990;
    background: rgba(8, 14, 22, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .sim-dlg {
    width: min(560px, 100%);
    max-height: min(70vh, 620px);
    display: flex;
    flex-direction: column;
    background: var(--bg-card);
    color: var(--text);
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.4);
    overflow: hidden;
  }
  .sim-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 14px;
    background: var(--accent-soft);
    border-bottom: 1px solid var(--border);
  }
  .sim-head h3 {
    margin: 0;
    font-size: 14px;
    color: var(--text-strong);
  }
  .sim-sub {
    display: block;
    margin-top: 2px;
    font-size: 11px;
    font-family: var(--font-mono);
    color: var(--text-muted);
  }
  .sim-x {
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 20px;
    line-height: 1;
    cursor: pointer;
    padding: 0 2px;
  }
  .sim-x:hover {
    color: var(--text-strong);
  }
  .sim-body {
    padding: 10px 14px;
    overflow: auto;
    display: grid;
    gap: 8px;
  }
  .sim-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
    padding: 7px 9px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card-2);
  }
  .sim-row.forced {
    border-color: var(--amber);
    box-shadow: inset 3px 0 0 var(--amber);
  }
  .sim-info {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 7px;
    min-width: 0;
  }
  .sim-lbl {
    font-size: 10px;
    font-weight: 700;
    color: var(--text-muted);
    min-width: 42px;
  }
  .sim-addr {
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 800;
    color: var(--accent-text);
  }
  .sim-sym {
    font-size: 11px;
    color: var(--text);
  }
  .sim-live {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }
  .sim-flag {
    font-size: 10px;
    font-weight: 800;
    color: var(--amber-text);
    background: var(--amber-soft);
    border: 1px solid var(--amber);
    border-radius: 4px;
    padding: 0 5px;
  }
  .sim-edit {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .sim-input {
    width: 92px;
    min-height: 28px;
    padding: 2px 6px;
    text-align: right;
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .sim-bit {
    min-width: 46px;
    min-height: 28px;
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    background: var(--bg-card);
    color: var(--text);
    font-family: var(--font-mono);
    font-weight: 800;
    cursor: pointer;
  }
  .sim-bit.on {
    background: var(--green);
    border-color: var(--green);
    color: var(--accent-contrast);
  }
  .sim-btn {
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    background: var(--bg-card);
    color: var(--text);
    padding: 4px 9px;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .sim-btn:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .sim-btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-contrast);
  }
  .sim-error {
    margin: 0;
    color: var(--red-text);
    font-size: 11px;
    font-weight: 600;
  }
  .sim-note {
    margin: 2px 0 0;
    font-size: 10.5px;
    color: var(--text-muted);
    line-height: 1.4;
  }
  .sim-foot {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    padding: 9px 14px;
    border-top: 1px solid var(--border);
    background: var(--bg-card-2);
  }
</style>
