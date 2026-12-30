<script lang="ts">
  /** One variable of a watch table: address, name, value and what may be done with it. */
  import { onDestroy } from "svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { formatted } from "../../shared/lib/valueFormat";
  import { formats } from "../../shared/stores/formats.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { ParsedVar } from "../../shared/ladder/address/addressFormat";
  import type { WatchColor, WatchItem, WatchSection, WatchTable } from "../../shared/types";
  import WatchCellConfig from "./WatchCellConfig.svelte";
  import WatchSlider from "./WatchSlider.svelte";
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
  /** A button that writes while it is held is down, by the pointer or a key. */
  let held = false;
  // It must not stay so when the cell goes away.
  onDestroy(() => {
    if (held && parsed) void holdBit(parsed, mode, false);
  });
</script>

{#snippet bit(parsed: ParsedVar, on: boolean)}
  {@const hold = (on: boolean) => {
    if (mode === "toggle" || held === on) return;
    held = on;
    void holdBit(parsed, mode, on);
  }}
  <button
    type="button"
    class="wf-bit"
    aria-label={[nameFor(parsed) || parsed.display, on ? "1" : "0"].join(", ")}
    class:on={on}
    aria-pressed={on}
    title={writeHint(mode)}
    onclick={() => {
      if (mode === "toggle") void toggleItem(parsed);
    }}
    onpointerdown={(e) => {
      if (mode !== "toggle") {
        e.currentTarget.setPointerCapture(e.pointerId);
        hold(true);
      }
    }}
    onpointerup={() => hold(false)}
    onpointercancel={() => hold(false)}
    onkeydown={(e) => {
      if (mode === "toggle" || (e.key !== "Enter" && e.key !== " ")) return;
      e.preventDefault();
      if (!e.repeat) hold(true);
    }}
    onkeyup={(e) => {
      if (mode !== "toggle" && (e.key === "Enter" || e.key === " ")) hold(false);
    }}
    onblur={() => hold(false)}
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

{#snippet number(value: number, address: string)}
  {@const ask = (e: MouseEvent) => formats.offer(e, String(value), "Word", address, item.format ?? "dec", (format) => plc.setWatchItemFormat(table.id, section.id, item.id, format ?? "dec"))}
  <button type="button" class="wf-num" title={t("Kliknij, aby zmienić format: dziesiętnie, szesnastkowo, binarnie")} onclick={ask} oncontextmenu={ask}>{formatted(String(value), "Word", item.format)}</button>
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
            {@render number(Number(val), parsed.display)}
          {:else}
            <span class="wf-bit ro" class:on={Boolean(val)}
              >{val ? "1" : "0"}</span
            >
          {/if}
        {:else if word}
          {@render number(Number(val), parsed.display)}
          {#if canForce(parsed)}
            <button
              type="button"
              class="wf-btn"
              title={t("Wymuś wartość…")}
              onclick={() => void openForce(parsed, item)}>{t("Force…")}</button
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
          aria-label={t("Usuń {0} z tabeli", parsed.display)}
          onclick={() => plc.removeWatchItem(table.id, section.id, item.id)}
          >×</button
        >
      {/if}
    </div>
    {#if item.slider && word && access === "rw" && canForce(parsed)}<WatchSlider {parsed} {item} value={Number(val)} />{/if}
    <div class="wf-desc" title={descFor(parsed)}>{descFor(parsed) || "—"}</div>
    {#if plc.watchMode === "edit"}
      <WatchCellConfig
        tableId={table.id}
        sectionId={section.id}
        {item}
        {word}
        writable={canForce(parsed)}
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
          aria-label={t("Usuń {0} z tabeli", item.address)}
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
    font-weight: 600;
    color: var(--tia-blue-dark);
    font-size: 14px;
    flex-shrink: 0;
  }
  .wf-tag {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--purple);
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-del {
    margin-left: auto;
    border: none;
    background: none;
    color: var(--text-muted);
    font-size: 16px;
    line-height: 1;
    width: 24px;
    height: 24px;
    padding: 0;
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
    padding: 0;
    border: 0;
    background: none;
    font-weight: 600;
    cursor: pointer;
    font-family: var(--font-mono);
    font-size: 16px;
    color: var(--tia-text);
  }
  .wf-btn {
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
    font-size: 12px;
    padding: 2px 6px;
  }
  .wf-btn:hover {
    border-color: var(--tia-blue-mid);
  }
  .wf-hand {
    font-size: 14px;
    line-height: 1;
    cursor: default;
    user-select: none;
  }
  .wf-cell.readonly {
    cursor: not-allowed;
  }
  .wf-cell.readonly.colored {
    /* No border-style/width changes here: blinking colour must not resize the cell. */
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
    font-size: 14px;
  }
  /* What the program writes: a dashed frame and no pointer, but a value as clear as any other. */
  .wf-cell.readonly .wf-bit {
    border: 1px dashed var(--border-strong);
    cursor: not-allowed;
  }
  .wf-bit {
    min-width: 34px;
    height: 24px;
    border: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    font-family: var(--font-mono);
    font-weight: 600;
    font-size: 14px;
    color: var(--text-strong);
  }
  .wf-bit.on {
    background: var(--green-solid);
    border-color: transparent;
    color: var(--accent-contrast);
  }
  .wf-bit.ro {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .wf-desc {
    font-size: 12px;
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
    font-size: 14px;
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
    width: 24px;
    height: 24px;
    line-height: 1;
    font-size: 12px;
    font-weight: 600;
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
