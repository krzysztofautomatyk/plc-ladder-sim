<script lang="ts">
  /** The bar above a network: number, comment and the ⋯ button. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { isModClick } from "../../../shared/lib/keys";
  import { ladder } from "../lib/ladderEditing.svelte";

  let {
    rungId,
    networkNo,
    comment,
    count,
    hidden,
    live,
    editable,
    collapsed,
    selected,
    chosen,
    onComment,
    onMenu,
  }: {
    rungId: string;
    networkNo: number;
    comment: string;
    /** Number of elements. */
    count: number;
    /** Faults that a collapsed network does not show. */
    hidden: number;
    live: boolean;
    editable: boolean;
    collapsed: boolean;
    selected: boolean;
    chosen: boolean;
    onComment?: (c: string) => void;
    onMenu?: (button: HTMLElement) => void;
  } = $props();

  function selectNetwork(e: MouseEvent) {
    e.stopPropagation();
    ladder.selectNetwork(rungId, e.shiftKey || isModClick(e) ? "toggle" : "single");
  }
</script>

<header class="hdr" class:selected class:chosen>
  {#if live}
    <button
      type="button"
      class="ico"
      aria-expanded={!collapsed}
      aria-label={collapsed ? t("Rozwiń Network {0}", networkNo) : t("Zwiń Network {0}", networkNo)}
      title={collapsed ? t("Rozwiń sieć") : t("Zwiń sieć")}
      onclick={(e) => {
        e.stopPropagation();
        ladder.toggleCollapsed(rungId);
      }}>{collapsed ? "▸" : "▾"}</button
    >
    <button
      type="button"
      class="badge"
      aria-pressed={chosen}
      onclick={selectNetwork}
      title={t("Zaznacz całą sieć (Shift dodaje kolejną)")}>{t("Network {0}", networkNo)}</button
    >
  {:else}
    <span class="badge">{t("Network {0}", networkNo)}</span>
  {/if}
  <input
    class="title"
    value={comment}
    readonly={!editable}
    aria-label={t("Komentarz do Network {0}", networkNo)}
    oninput={(e) => {
      if (editable) onComment?.(e.currentTarget.value);
    }}
    onclick={(e) => e.stopPropagation()}
    placeholder={editable ? t("Komentarz do sieci…") : ""}
  />
  {#if collapsed && hidden}
    <span class="count" title={t("Błędy w zwiniętej sieci")}>{hidden}</span>
  {/if}
  {#if collapsed}
    <span class="note">{t("{0} el.", count)}</span>
  {/if}
  {#if editable && onMenu}
    <button
      type="button"
      class="ico"
      aria-haspopup="menu"
      aria-label={t("Polecenia dla Network {0}", networkNo)}
      title={t("Polecenia dla sieci")}
      onclick={(e) => {
        e.stopPropagation();
        onMenu(e.currentTarget);
      }}>⋯</button
    >
  {/if}
</header>

<style>
  .hdr {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 6px;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--border-subtle);
    border-radius: 7px 7px 0 0;
  }
  .hdr:last-child {
    border-bottom: 0;
    border-radius: 7px;
  }
  .hdr.selected {
    background: var(--accent-soft);
  }
  .hdr.chosen {
    background: color-mix(in srgb, var(--accent) 26%, var(--bg-card));
  }
  .badge {
    flex-shrink: 0;
    border: 0;
    padding: 3px 6px;
    border-radius: 5px;
    background: transparent;
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-strong);
  }
  .ico {
    flex-shrink: 0;
    width: 24px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1;
  }
  button.badge,
  .ico {
    cursor: pointer;
  }
  button.badge:hover,
  .ico:hover {
    background: var(--bg-hover);
    color: var(--text-strong);
  }
  .title {
    flex: 1;
    min-width: 120px;
    border: 1px solid transparent;
    background: transparent;
    font-size: 11.5px;
    padding: 2px 6px;
    color: var(--text-muted);
  }
  .title:not([readonly]):hover {
    border-color: var(--border-subtle);
  }
  .title:not([readonly]):focus {
    outline: none;
    border-color: var(--accent);
    background: var(--bg-card);
    color: var(--text);
  }
  .note {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .count {
    min-width: 16px;
    padding: 0 4px;
    box-sizing: border-box;
    border-radius: 8px;
    background: var(--red);
    color: #fff;
    font-size: 10.5px;
    font-weight: 800;
    line-height: 16px;
    text-align: center;
  }
</style>
