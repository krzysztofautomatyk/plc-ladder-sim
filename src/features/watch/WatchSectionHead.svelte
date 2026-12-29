<script lang="ts">
  /** The bar above a section of a watch table: its name, order and menu. */
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { WatchSection, WatchTable } from "../../shared/types";

  let {
    table,
    section,
    index: si,
    menuOpen,
    onmenu,
  }: {
    table: WatchTable;
    section: WatchSection;
    index: number;
    menuOpen: boolean;
    onmenu: (open: boolean) => void;
  } = $props();
</script>

<div
  class="wf-sec-head"
  class:sec-hidden={section.collapsed === true}
  class:work={plc.watchMode === "work"}
>
  {#if plc.watchMode === "edit"}
    <span class="wf-order">
      <button
        type="button"
        class="wf-ord"
        title={t("Przesuń sekcję wcześniej")}
        aria-label={t("Przesuń sekcję wcześniej")}
        disabled={si === 0}
        onclick={() => plc.moveWatchSection(table.id, section.id, -1)}>↑</button
      >
      <button
        type="button"
        class="wf-ord"
        title={t("Przesuń sekcję później")}
        aria-label={t("Przesuń sekcję później")}
        disabled={si === table.sections.length - 1}
        onclick={() => plc.moveWatchSection(table.id, section.id, 1)}>↓</button
      >
    </span>
    <input
      class="wf-sec-name"
      value={section.name}
      oninput={(e) =>
        plc.renameWatchSection(table.id, section.id, e.currentTarget.value)}
      title={t("Nazwa sekcji")}
    />
  {:else}
    <span class="wf-sec-title">{section.name}</span>
  {/if}
  {#if plc.watchMode === "edit"}
    <span class="wf-sec-count">{t("{0} zm.", section.items.length)}</span>
  {/if}
  <button
    type="button"
    class="wf-mini wf-collapse-btn"
    aria-expanded={section.collapsed !== true}
    title={section.collapsed ? t("Pokaż zawartość sekcji") : t("Ukryj zawartość sekcji")}
    onclick={() => plc.toggleWatchSectionCollapsed(table.id, section.id)}
    >{section.collapsed ? t("Pokaż") : t("Ukryj")}</button
  >
  {#if plc.watchMode === "edit"}
    <button
      type="button"
      class="wf-mini wf-sec-del"
      onclick={() => plc.removeWatchSection(table.id, section.id)}>{t("Usuń sekcję")}</button
    >
  {/if}
  <div class="wf-sec-more">
    <button
      type="button"
      class="wf-mini wf-more-btn"
      aria-haspopup="menu"
      aria-expanded={menuOpen}
      aria-label={t("Opcje sekcji {0}: Pokaż / Ukryj", section.name)}
      title={t("Opcje sekcji: Pokaż / Ukryj")}
      onclick={(e) => {
        e.stopPropagation();
        onmenu(!menuOpen);
      }}>⋯</button
    >
    {#if menuOpen}
      <div class="wf-sec-menu" role="menu" aria-label={t("Opcje sekcji {0}", section.name)}>
        <button
          type="button"
          role="menuitem"
          onclick={() => {
            plc.toggleWatchSectionCollapsed(table.id, section.id);
            onmenu(false);
          }}
          >{section.collapsed ? t("Pokaż") : t("Ukryj")}</button
        >
        {#if plc.watchMode === "edit"}
          <div class="wf-sec-menu-sep"></div>
          <button
            type="button"
            role="menuitem"
            disabled={si === 0}
            onclick={() => {
              plc.moveWatchSection(table.id, section.id, -1);
              onmenu(false);
            }}>{t("Przenieś wcześniej")}</button
          >
          <button
            type="button"
            role="menuitem"
            disabled={si === table.sections.length - 1}
            onclick={() => {
              plc.moveWatchSection(table.id, section.id, 1);
              onmenu(false);
            }}>{t("Przenieś później")}</button
          >
          <div class="wf-sec-menu-sep"></div>
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              plc.removeWatchSection(table.id, section.id);
              onmenu(false);
            }}>{t("Usuń sekcję")}</button
          >
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .wf-sec-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
    padding: 5px 8px;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--tia-border-light);
    min-width: 0;
    position: relative;
  }
  .wf-sec-head.work {
    padding: 3px 8px;
    min-height: 24px;
  }
  .wf-sec-head.work .wf-sec-title {
    font-size: 11px;
  }
  .wf-sec-title {
    font-weight: 700;
    color: var(--tia-blue-dark);
    font-size: 12px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-sec-head.sec-hidden {
    background: var(--bg-hover);
  }
  .wf-sec-head .wf-mini {
    margin-left: 4px;
  }
  .wf-sec-head .wf-collapse-btn {
    margin-left: auto;
    min-width: 46px;
    text-align: center;
  }
  .wf-sec-head .wf-collapse-btn + .wf-mini {
    margin-left: 4px;
  }
  .wf-sec-name {
    flex: 1 1 110px;
    max-width: 340px;
    min-width: 0;
    font-weight: 700;
    color: var(--tia-blue-dark);
    border-color: transparent;
    background: transparent;
  }
  .wf-sec-name:focus {
    background: var(--bg-card);
    border-color: var(--tia-blue-mid);
  }
  .wf-sec-count {
    font-size: 10px;
    color: var(--tia-muted);
  }
  .wf-mini {
    margin-left: auto;
    border: 1px solid var(--tia-border-light);
    background: var(--bg-card);
    color: var(--tia-muted);
    border-radius: 2px;
    padding: 2px 7px;
    font-size: 11px;
  }
  .wf-mini:hover {
    border-color: var(--tia-fault);
    color: var(--tia-fault);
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
  .wf-sec-more {
    position: relative;
    display: inline-flex;
    margin-left: 2px;
  }
  .wf-sec-head .wf-sec-more .wf-more-btn {
    margin-left: 0;
    min-width: 24px;
    padding: 1px 6px;
    font-weight: 800;
    letter-spacing: 0.05em;
  }
  .wf-sec-menu {
    position: absolute;
    right: 0;
    top: calc(100% + 3px);
    z-index: 40;
    min-width: 155px;
    padding: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 7px;
    box-shadow: var(--shadow-lg);
    display: flex;
    flex-direction: column;
  }
  .wf-sec-menu button {
    border: none;
    background: transparent;
    color: var(--text);
    text-align: left;
    padding: 5px 8px;
    border-radius: 5px;
    font-size: 11px;
    white-space: nowrap;
  }
  .wf-sec-menu button:hover:not(:disabled) {
    background: var(--accent);
    color: #fff;
  }
  .wf-sec-menu-sep {
    height: 1px;
    margin: 3px 4px;
    background: var(--border-subtle);
  }
</style>
