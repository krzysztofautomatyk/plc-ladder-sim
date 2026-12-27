<script lang="ts">
  /**
   * Edit → Search usage: find where a bit, word or tag is used in any PLC
   * program and jump straight to that network (and highlight the element).
   */
  import { plc } from "../../../shared/stores/plc.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import {
    collectProgramUsage,
    searchProgramUsage,
    type AddressUsage,
  } from "../lib/addressUsage";

  interface Props {
    onClose: () => void;
  }
  let { onClose }: Props = $props();

  let query = $state("");
  let inputEl = $state<HTMLInputElement | null>(null);

  const usage = $derived(collectProgramUsage(plc.programs));
  const results = $derived(searchProgramUsage(usage, query, plc.symbols));
  const trimmed = $derived(query.trim());

  $effect(() => {
    inputEl?.focus();
  });

  function symbolFor(u: AddressUsage) {
    return plc.symbols.find(
      (s) => s.area === u.address.area && s.index === u.address.index,
    );
  }

  function metaFor(u: AddressUsage): string {
    const sym = symbolFor(u);
    const parts = [u.role];
    if (u.elementLabel) parts.push(u.elementLabel);
    if (sym) parts.push(sym.comment ? `${sym.name} (${sym.comment})` : sym.name);
    return parts.join(" · ");
  }

  function jump(u: AddressUsage) {
    if (plc.jumpToRung(u.programId, u.rungId, u.elementId)) {
      plc.message = `${u.addressDisplay} → ${u.programName}, Network ${u.network}`;
      onClose();
    }
  }

  function onInputKey(e: KeyboardEvent) {
    if (e.key === "Enter" && results.length > 0) {
      e.preventDefault();
      jump(results[0]!);
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
/>

<div
  class="modal-backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div
    class="modal-card usage-dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="usage-search-title"
  >
    <header class="force-hdr">
      <h3 id="usage-search-title">
        <Icon name="search" size={15} /> Search usage
      </h3>
      <button
        type="button"
        class="force-x"
        title="Close"
        aria-label="Close"
        onclick={onClose}
      >
        <Icon name="x" size={15} />
      </button>
    </header>

    <div class="force-body usage-body">
      <label class="usage-field">
        <span>Adres lub nazwa tagu</span>
        <div class="usage-input-wrap">
          <Icon name="search" size={14} />
          <input
            bind:this={inputEl}
            type="search"
            bind:value={query}
            onkeydown={onInputKey}
            placeholder="np. Q0, R20, R1.3, T2, Start_PB"
            aria-label="Address or tag to search"
            autocomplete="off"
            spellcheck="false"
          />
        </div>
      </label>
      <p class="usage-hint">
        Wpisz bit, rejestr lub tag. Kliknij wynik (lub naciśnij Enter), aby otworzyć
        program i przejść od razu do networku, w którym adres jest użyty.
      </p>

      {#if trimmed}
        <div class="usage-count" role="status">
          {#if results.length === 0}
            Brak użyć dla „{trimmed}” w programach projektu.
          {:else}
            {results.length} {results.length === 1 ? "użycie" : results.length < 5 ? "użycia" : "użyć"}
            dla „{trimmed}”
          {/if}
        </div>
      {/if}

      <div class="usage-list">
        {#each results as u (u.programId + ":" + u.rungId + ":" + u.elementId + ":" + u.role + ":" + u.addressDisplay)}
          <button
            type="button"
            class="usage-row"
            title={`${u.programName} · Network ${u.network}${u.rungComment ? ` — ${u.rungComment}` : ""}`}
            data-usage-program={u.programId}
            data-usage-rung={u.rungId}
            data-usage-element={u.elementId}
            onclick={() => jump(u)}
          >
            <span class="usage-addr">{u.addressDisplay}</span>
            <span class="usage-main">
              <span class="usage-top">
                <strong>{u.programName}</strong>
                <span class="usage-net">Network {u.network}</span>
                {#if !u.rungEnabled}<span class="usage-off">disabled</span>{/if}
              </span>
              <span class="usage-comment">
                {u.rungComment || "(no network comment)"}
              </span>
              <span class="usage-meta">{metaFor(u)}</span>
            </span>
            <span class="usage-go">Open ↗</span>
          </button>
        {/each}
        {#if !trimmed}
          <p class="usage-empty">
            Wpisz adres (I / Q / M / R / MR / IW / T / C / TV / CV) albo nazwę tagu,
            np. <code>Q0</code>, <code>R100</code>, <code>R1.3</code>, <code>T0</code>
            lub <code>Start_PB</code>.
          </p>
        {:else if results.length === 0}
          <p class="usage-empty">
            Sprawdź pisownię adresu lub tagu. Wyszukiwanie obejmuje wszystkie programy
            i wszystkie networki w projekcie.
          </p>
        {/if}
      </div>
    </div>

    <footer class="force-ftr">
      <span class="usage-footer-hint">Enter = pierwsze trafienie · Esc = zamknij</span>
      <button type="button" class="tia-btn" onclick={onClose}>Zamknij</button>
    </footer>
  </div>
</div>

<style>
  .usage-dialog {
    width: min(680px, calc(100vw - 32px));
    max-height: min(680px, calc(100vh - 48px));
  }
  h3 {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .usage-body {
    gap: 8px;
    min-height: 0;
  }
  .usage-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .usage-input-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    border: 1.5px solid var(--accent);
    border-radius: 8px;
    background: var(--bg-input);
    color: var(--text-muted);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .usage-input-wrap input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    padding: 9px 0;
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--text-strong);
  }
  .usage-hint {
    margin: 0;
    font-size: 11px;
    line-height: 1.45;
    color: var(--text-muted);
  }
  .usage-count {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent-text);
  }
  .usage-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 80px;
    max-height: 360px;
    overflow: auto;
    padding: 2px;
  }
  .usage-row {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    width: 100%;
    padding: 7px 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    background: var(--bg-card);
    color: var(--text);
    text-align: left;
  }
  .usage-row:hover,
  .usage-row:focus-visible {
    border-color: var(--accent);
    background: var(--accent-soft);
    outline: none;
  }
  .usage-addr {
    flex-shrink: 0;
    min-width: 62px;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--bg-active);
    color: var(--accent-text);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 800;
    text-align: center;
  }
  .usage-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .usage-top {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 11.5px;
  }
  .usage-top strong {
    color: var(--text-strong);
  }
  .usage-net {
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--accent-soft);
    color: var(--accent-text);
    font-size: 10px;
    font-weight: 700;
  }
  .usage-off {
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 9.5px;
    font-weight: 700;
  }
  .usage-comment {
    display: block;
    font-size: 10.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .usage-meta {
    display: block;
    font-size: 10px;
    color: var(--text-faint);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .usage-go {
    flex-shrink: 0;
    align-self: center;
    font-size: 10px;
    font-weight: 700;
    color: var(--accent-text);
    white-space: nowrap;
  }
  .usage-empty {
    margin: 0;
    padding: 16px 10px;
    text-align: center;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--text-muted);
  }
  .usage-empty code {
    font-family: var(--font-mono);
    color: var(--accent-text);
    background: var(--accent-soft);
    padding: 1px 4px;
    border-radius: 3px;
  }
  .usage-footer-hint {
    margin-right: auto;
    align-self: center;
    font-size: 10px;
    color: var(--text-muted);
  }
</style>
