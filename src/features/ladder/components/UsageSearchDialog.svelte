<script lang="ts">
  /**
   * Edit → Search usage: find where a bit, word or tag is used in any PLC
   * program and jump straight to that network (and highlight the element).
   */
  import { t } from "../../../shared/i18n/index.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import {
    collectProgramUsage,
    searchProgramUsage,
    type AddressUsage,
  } from "../../../shared/ladder/address/addressUsage";

  interface Props {
    onClose: () => void;
  }
  let { onClose }: Props = $props();

  let query = $state("");

  const usage = $derived(collectProgramUsage(plc.programs));
  const results = $derived(searchProgramUsage(usage, query, plc.symbols));
  const trimmed = $derived(query.trim());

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
      plc.message = t("{0} → {1}, Network {2}", u.addressDisplay, u.programName, u.network);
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

<Dialog title={t("Szukaj użycia")} width={680} {onClose}>
  <div class="usage-body">
      <label class="usage-field">
        <span>{t("Adres lub nazwa tagu")}</span>
        <div class="usage-input-wrap">
          <Icon name="search" size={14} />
          <input
            data-autofocus
            type="search"
            bind:value={query}
            onkeydown={onInputKey}
            placeholder={t("np. Q0, R20, R1.3, T2, Start_PB")}
            aria-label={t("Adres lub nazwa tagu")}
            autocomplete="off"
            spellcheck="false"
          />
        </div>
      </label>
      <p class="usage-hint">
        {t("Wpisz bit, rejestr lub tag. Kliknij wynik (lub naciśnij Enter), aby otworzyć program i przejść od razu do sieci, w której adres jest użyty.")}
      </p>

      {#if trimmed}
        <div class="usage-count" role="status">
          {#if results.length === 0}
            {t("Brak użyć dla „{0}” w programach projektu.", trimmed)}
          {:else}
            {t("{0} {1} dla „{2}”", results.length, results.length === 1 ? t("użycie") : results.length < 5 ? t("użycia") : t("użyć"), trimmed)}
          {/if}
        </div>
      {/if}

      <div class="usage-list">
        {#each results as u (u.programId + ":" + u.rungId + ":" + u.elementId + ":" + u.role + ":" + u.addressDisplay)}
          <button
            type="button"
            class="usage-row"
            title={t("{0} · Network {1}{2}", u.programName, u.network, u.rungComment ? ` — ${u.rungComment}` : "")}
            data-usage-program={u.programId}
            data-usage-rung={u.rungId}
            data-usage-element={u.elementId}
            onclick={() => jump(u)}
          >
            <span class="usage-addr">{u.addressDisplay}</span>
            <span class="usage-main">
              <span class="usage-top">
                <strong>{u.programName}</strong>
                <span class="usage-net">{t("Network {0}", u.network)}</span>
                {#if !u.rungEnabled}<span class="usage-off">{t("wyłączona")}</span>{/if}
              </span>
              <span class="usage-comment">
                {u.rungComment || t("(bez komentarza)")}
              </span>
              <span class="usage-meta">{metaFor(u)}</span>
            </span>
            <span class="usage-go">{t("Otwórz ↗")}</span>
          </button>
        {/each}
        {#if !trimmed}
          <p class="usage-empty">
            {t("Wpisz adres (I / Q / M / R / MR / IW / T / C / TV / CV) albo nazwę tagu, np.")} <code>Q0</code>, <code>R100</code>, <code>R1.3</code>, <code>T0</code>
            {t("lub")} <code>Start_PB</code>.
          </p>
        {:else if results.length === 0}
          <p class="usage-empty">
            {t("Sprawdź pisownię adresu lub tagu. Wyszukiwanie obejmuje wszystkie programy i wszystkie sieci w projekcie.")}
          </p>
        {/if}
      </div>
    </div>

  {#snippet footer()}
    <span class="usage-footer-hint">{t("Enter = pierwsze trafienie · Esc = zamknij")}</span>
    <button type="button" class="tia-btn" onclick={onClose}>{t("Zamknij")}</button>
  {/snippet}
</Dialog>

<style>
  .usage-body {
    display: flex;
    flex-direction: column;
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
