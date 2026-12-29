<script lang="ts">
  /**
   * Simulation popup for a ladder block: shows every operated address with its
   * live value and lets the user force/release it without editing the program.
   */
  import { t } from "../../../shared/i18n/index.svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import NumberInput from "../../../shared/components/NumberInput.svelte";
  import type { LadderElement } from "../../../shared/types";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { formatAddress } from "../../../shared/ladder/address/addressFormat";
  import { readMemoryValue } from "../../../shared/ladder/memoryRead";
  import {
    fieldIsBitLike,
    forceForAddress,
    forceTarget,
    simulationFields,
    type SimulationField,
  } from "../../../shared/ladder/simulation";
  import { getRegistryEntry } from "../../../shared/ladder/elements";

  let { element, onClose }: { element: LadderElement; onClose: () => void } = $props();

  let drafts = $state<Record<string, number>>({});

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

  const readShown = (field: SimulationField): number =>
    forceForAddress(forces, field.address)?.value ?? Number(readMemoryValue(plc.memory, field.address));

  async function applyWord(field: SimulationField) {
    const value = drafts[field.key] ?? readShown(field);
    const target = forceTarget(field.address);
    await plc.setForce(target.area, target.index, value, target.bit);
  }

  async function toggleField(field: SimulationField) {
    const current = readShown(field);
    const target = forceTarget(field.address);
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
</script>

<Dialog title={t("Symulacja — {0}", title)} {subtitle} width={560} {onClose}>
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
            <span class="sim-live">{t("teraz: {0}", shown)}</span>
            {#if forced}<span class="sim-flag">F = {forced.value}</span>{/if}
          </div>
          <div class="sim-edit">
            {#if bitLike}
              <button
                type="button"
                class="sim-bit"
                class:on={shown !== 0}
                title={t("Kliknij, aby wymusić przeciwną wartość")}
                onclick={() => void toggleField(field)}
                >{shown ? "1" : "0"}</button
              >
            {:else}
              <NumberInput
                class="sim-input"
                max={65535}
                label={t("Wartość {0}", formatAddress(field.address))}
                value={drafts[field.key] ?? Number(shown)}
                oninput={(n) => (drafts = { ...drafts, [field.key]: n })}
                onEnter={() => void applyWord(field)}
              />
              <button type="button" class="sim-btn primary" onclick={() => void applyWord(field)}
                >{t("Wymuś")}</button
              >
            {/if}
            {#if forced}
              <button type="button" class="sim-btn" onclick={() => void releaseField(field)}
                >{t("Zwolnij")}</button
              >
            {/if}
          </div>
        </div>
      {/each}
      {#if "timer_index" in element || "counter_index" in element}
        <p class="sim-note">
          {t("W symulacji możesz wymusić ET/Q (TV/T) lub CV/Q (CV/C) oraz adresy wyjść. Preset PT/PV zmienisz w trybie edycji.")}
        </p>
      {/if}
    </div>

  {#snippet footer()}
    {#if forces.length > 0}
      <button type="button" class="tia-btn" onclick={() => void plc.releaseAllForces()}
        >{t("Zwolnij wszystkie ({0})", forces.length)}</button
      >
    {/if}
    <button type="button" class="tia-btn tia-btn-primary" onclick={onClose}>{t("Zamknij")}</button>
  {/snippet}
</Dialog>

<style>
  .sim-body {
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
  .sim-edit :global(.sim-input) {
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
  .sim-note {
    margin: 2px 0 0;
    font-size: 10.5px;
    color: var(--text-muted);
    line-height: 1.4;
  }
</style>
