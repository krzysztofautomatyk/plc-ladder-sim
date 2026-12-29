<script lang="ts">
  /** One variable of a watch table: address, name, value and what may be done with it. */
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { ParsedVar } from "../../shared/ladder/address/addressFormat";
  import type { WatchColor, WatchItem, WatchSection, WatchTable } from "../../shared/types";
  import WatchCellConfig from "./WatchCellConfig.svelte";
  import {
    accessOf,
    canForce,
    canToggleCoil,
    canToggleInput,
    colorNow,
    descFor,
    holdBit,
    isWord,
    itemParsed,
    nameFor,
    openForce,
    toggleItem,
    valueOf,
    writeHint,
    writeModeOf,
  } from "./watchCell";

  let {
    table,
    section,
    item,
    index: ii,
    colors,
  }: {
    table: WatchTable;
    section: WatchSection;
    item: WatchItem;
    index: number;
    colors: WatchColor[];
  } = $props();

  const parsed = $derived(itemParsed(item));
  const access = $derived(accessOf(item));
  const mode = $derived(writeModeOf(item));
  const color = $derived(colorNow(item, parsed, colors));
</script>

{#snippet bit(parsed: ParsedVar, on: boolean)}
  <button
    type="button"
    class="wf-bit"
    class:on={on}
    aria-pressed={on}
    title={writeHint(mode)}
    onclick={() => {
      if (mode === "toggle") void toggleItem(parsed);
    }}
    onpointerdown={(e) => {
      if (mode !== "toggle") {
        e.currentTarget.setPointerCapture(e.pointerId);
        void holdBit(parsed, mode, true);
      }
    }}
    onpointerup={() => {
      if (mode !== "toggle") void holdBit(parsed, mode, false);
    }}
    onpointercancel={() => {
      if (mode !== "toggle") void holdBit(parsed, mode, false);
    }}
    >{on ? "1" : "0"}</button
  >
  {#if mode !== "toggle"}
    <span
      class="wf-hand"
      role="img"
      aria-label={t("Przytrzymaj")}
      title={writeHint(mode)}>✋</span
    >
  {/if}
{/snippet}

<div
  class="wf-cell"
  class:invalid={!parsed}
  class:colored={color !== null}
  class:readonly={access === "ro"}
  class:work={plc.watchMode === "work"}
  style={color ? `background:${color.background};color:${color.foreground}` : ""}
  title={parsed ? descFor(parsed) : ""}
  data-access={access}
  aria-disabled={access === "ro" ? "true" : undefined}
>
  {#if parsed}
    {@const val = valueOf(parsed)}
    {@const word = isWord(parsed)}
    <div class="wf-line1">
      <span class="wf-addr">{parsed.display}</span>
      <span class="wf-tag" title={nameFor(parsed)}>{nameFor(parsed)}</span>
      <span class="wf-value">
        {#if access === "ro"}
          {#if word}
            <strong class="wf-num">{String(val)}</strong>
          {:else}
            <span class="wf-bit ro" class:on={Boolean(val)}
              >{val ? "1" : "0"}</span
            >
          {/if}
        {:else if word}
          <strong class="wf-num">{String(val)}</strong>
          {#if canForce(parsed)}
            <button
              type="button"
              class="wf-btn"
              title={t("Wymuś wartość…")}
              onclick={() => void openForce(parsed)}>{t("Force…")}</button
            >
          {/if}
        {:else if canToggleInput(parsed) || canToggleCoil(parsed)}
          {@render bit(parsed, Boolean(val))}
        {:else}
          <span class="wf-bit ro" class:on={Boolean(val)}
            >{val ? "1" : "0"}</span
          >
        {/if}
      </span>
      {#if plc.watchMode === "edit"}
        <span class="wf-order wf-item-order">
          <button
            type="button"
            class="wf-ord"
            title={t("Przesuń wcześniej")}
            aria-label={t("Przesuń wcześniej")}
            disabled={ii === 0}
            onclick={() => plc.moveWatchItem(table.id, section.id, item.id, -1)}
            >↑</button
          >
          <button
            type="button"
            class="wf-ord"
            title={t("Przesuń później")}
            aria-label={t("Przesuń później")}
            disabled={ii === section.items.length - 1}
            onclick={() => plc.moveWatchItem(table.id, section.id, item.id, 1)}
            >↓</button
          >
        </span>
        <button
          type="button"
          class="wf-del"
          title={t("Usuń z tabeli")}
          onclick={() => plc.removeWatchItem(table.id, section.id, item.id)}
          >×</button
        >
      {/if}
    </div>
    <div class="wf-desc" title={descFor(parsed)}>{descFor(parsed) || "—"}</div>
    {#if plc.watchMode === "edit"}
      <WatchCellConfig
        tableId={table.id}
        sectionId={section.id}
        {item}
        {word}
        {colors}
        colored={color !== null}
      />
    {/if}
  {:else}
    <div class="wf-line1">
      <div class="wf-invalid">{t("Nieprawidłowy adres: {0}", item.address)}</div>
      {#if plc.watchMode === "edit"}
        <button
          type="button"
          class="wf-del"
          onclick={() => plc.removeWatchItem(table.id, section.id, item.id)}
          >×</button
        >
      {/if}
    </div>
  {/if}
</div>

<style>
  .wf-cell {
    min-width: 0;
    overflow: hidden;
    border: 0;
    border-right: 1px solid var(--tia-border-light);
    border-bottom: 1px solid var(--tia-border-light);
    padding: 6px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    box-sizing: border-box;
    background: var(--bg-card);
  }
  .wf-cell.invalid {
    background: var(--red-soft);
    color: var(--tia-fault);
  }
  .wf-line1 {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 3px 5px;
    min-width: 0;
  }
  .wf-addr {
    font-family: var(--font-mono);
    font-weight: 800;
    color: var(--tia-blue-dark);
    font-size: 11px;
    flex-shrink: 0;
  }
  .wf-tag {
    font-family: var(--font-mono);
    font-weight: 700;
    color: var(--purple);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-del {
    margin-left: auto;
    border: none;
    background: none;
    color: var(--border);
    font-size: 15px;
    line-height: 1;
    padding: 0 2px;
    flex-shrink: 0;
  }
  .wf-del:hover {
    color: var(--tia-fault);
  }
  .wf-value {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
    flex-shrink: 0;
    max-width: 100%;
  }
  .wf-num {
    font-family: var(--font-mono);
    font-size: 15px;
    color: var(--tia-text);
  }
  .wf-btn {
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
    border-radius: 2px;
    font-size: 10px;
    padding: 2px 6px;
  }
  .wf-btn:hover {
    border-color: var(--tia-blue-mid);
  }
  .wf-hand {
    font-size: 13px;
    line-height: 1;
    cursor: default;
    user-select: none;
  }
  .wf-cell.readonly {
    background: var(--bg-hover);
    box-shadow: inset 0 0 0 1px transparent;
    cursor: not-allowed;
  }
  .wf-cell.readonly.colored {
    /* No border-style/width changes here: blinking colour must not resize the cell. */
    filter: saturate(0.68) brightness(0.92);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
  .wf-cell.work {
    padding: 4px 6px;
    gap: 2px;
  }
  .wf-cell.work .wf-value {
    order: -2;
    margin-right: 2px;
  }
  .wf-cell.work .wf-tag {
    order: -1;
    flex: 1;
  }
  .wf-cell.work .wf-addr {
    order: 0;
    font-size: 10px;
    opacity: 0.72;
  }
  .wf-cell.readonly:not(.colored) .wf-addr,
  .wf-cell.readonly:not(.colored) .wf-tag,
  .wf-cell.readonly:not(.colored) .wf-desc,
  .wf-cell.readonly:not(.colored) .wf-num,
  .wf-cell.readonly:not(.colored) .wf-value {
    color: var(--text-faint);
  }
  .wf-cell.readonly .wf-bit {
    background: var(--bg-card-2);
    border: 1px dashed var(--border);
    color: var(--text-faint);
    cursor: not-allowed;
    opacity: 0.85;
  }
  .wf-cell.readonly.colored .wf-bit {
    background: var(--bg-hover);
    border-color: currentColor;
    color: inherit;
    opacity: 0.7;
  }
  .wf-cell.readonly.colored .wf-addr,
  .wf-cell.readonly.colored .wf-tag,
  .wf-cell.readonly.colored .wf-desc,
  .wf-cell.readonly.colored .wf-num {
    opacity: 0.85;
  }
  .wf-bit {
    min-width: 34px;
    height: 24px;
    border: 1px solid var(--tia-border);
    border-radius: 3px;
    background: var(--bg-card-2);
    font-family: var(--font-mono);
    font-weight: 800;
    font-size: 12px;
    color: var(--text-strong);
  }
  .wf-bit.on {
    background: var(--tia-online);
    border-color: #1e7a42;
    color: var(--accent-contrast);
  }
  .wf-bit.ro {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .wf-desc {
    font-size: 10px;
    color: var(--tia-muted);
    line-height: 1.25;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    min-height: 12px;
  }
  .wf-invalid {
    font-size: 11px;
    font-weight: 600;
  }
  .wf-order {
    display: inline-flex;
    gap: 2px;
    align-items: center;
  }
  .wf-ord {
    border: 1px solid var(--tia-border-light);
    background: var(--bg-card);
    color: var(--tia-blue-dark);
    border-radius: 2px;
    width: 18px;
    height: 18px;
    line-height: 1;
    font-size: 10px;
    font-weight: 700;
    padding: 0;
    flex-shrink: 0;
  }
  .wf-ord:hover:not(:disabled) {
    background: var(--tia-select);
    border-color: var(--tia-blue-mid);
  }
  .wf-ord:disabled {
    opacity: 0.3;
  }
  .wf-item-order {
    margin-left: auto;
  }
  .wf-cell.colored {
    border-color: var(--border-strong);
  }
  .wf-cell.colored .wf-addr,
  .wf-cell.colored .wf-tag,
  .wf-cell.colored .wf-desc,
  .wf-cell.colored .wf-num {
    color: inherit;
  }
  .wf-cell.colored .wf-bit,
  .wf-cell.colored .wf-btn {
    background: var(--bg-active);
    border-color: currentColor;
    color: inherit;
  }
  .wf-cell.colored .wf-bit.on {
    background: var(--border-strong);
    border-color: currentColor;
    color: inherit;
  }
  .wf-cell.colored .wf-del {
    color: inherit;
    opacity: 0.75;
  }
  .wf-cell.colored .wf-ord {
    background: var(--bg-hover);
    color: inherit;
    border-color: currentColor;
  }
</style>
