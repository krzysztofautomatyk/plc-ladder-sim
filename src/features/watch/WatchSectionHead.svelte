<script lang="ts">
  /** The bar above a section of a watch table: its name, order and menu. */
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { WatchSection, WatchTable } from "../../shared/types";

  let {
    table,
    section,
    index: si,
  }: {
    table: WatchTable;
    section: WatchSection;
    index: number;
  } = $props();

  let menu = $state.raw<MenuRequest | null>(null);
  function open(e: MouseEvent & { currentTarget: HTMLElement }) {
    if (menu) return void (menu = null);
    const at = e.currentTarget.getBoundingClientRect();
    const own = [table.id, section.id] as const;
    menu = {
      x: at.right - 230,
      y: at.bottom + 2,
      label: t("Opcje sekcji {0}", section.name),
      sections: [
        { items: [{ label: section.collapsed ? t("Pokaż") : t("Ukryj"), run: () => plc.toggleWatchSectionCollapsed(...own) }] },
        ...(plc.watchMode === "edit"
          ? [
              {
                items: [
                  { label: t("Przenieś wcześniej"), disabled: si === 0, run: () => plc.moveWatchSection(...own, -1) },
                  { label: t("Przenieś później"), disabled: si === table.sections.length - 1, run: () => plc.moveWatchSection(...own, 1) },
                ],
              },
              { items: [{ label: t("Usuń sekcję"), danger: true, run: () => plc.removeWatchSection(...own) }] },
            ]
          : []),
      ],
    };
  }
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
      aria-label={t("Nazwa sekcji")}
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
      aria-expanded={!!menu}
      aria-label={t("Opcje sekcji {0}: Pokaż / Ukryj", section.name)}
      title={t("Opcje sekcji: Pokaż / Ukryj")}
      onclick={open}>⋯</button
    >
  </div>
</div>
{#if menu}<ContextMenu {...menu} keep=".wf-more-btn" onClose={() => (menu = null)} />{/if}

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
    font-size: 14px;
  }
  .wf-sec-title {
    font-weight: 600;
    color: var(--tia-blue-dark);
    font-size: 14px;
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
    font-weight: 600;
    color: var(--tia-blue-dark);
    border-color: transparent;
    background: transparent;
  }
  .wf-sec-name:focus {
    background: var(--bg-card);
    border-color: var(--tia-blue-mid);
  }
  .wf-sec-count {
    font-size: 12px;
    color: var(--tia-muted);
  }
  .wf-mini {
    margin-left: auto;
    border: 1px solid var(--tia-border-light);
    background: var(--bg-card);
    color: var(--tia-muted);
    padding: 2px 7px;
    font-size: 12px;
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
  .wf-sec-more {
    position: relative;
    display: inline-flex;
    margin-left: 2px;
  }
  .wf-sec-head .wf-sec-more .wf-more-btn {
    margin-left: 0;
    min-width: 24px;
    padding: 1px 6px;
    font-weight: 600;
  }
</style>
