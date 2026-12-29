<script lang="ts">
  /** Where the open block stands among the calls: the way from above, who calls it and whom it calls. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { kindOf, labelOf, mirror } from "../mirror.svelte";
  import type { MirrorCall, MirrorItem } from "../../../shared/types/mirror";

  let { item }: { item: MirrorItem } = $props();
  let open = $state<"" | "up" | "down">("");
  const up = $derived(mirror.callers.get(item.id) ?? []);
  const down = $derived(mirror.callees.get(item.id) ?? []);
  const of = (id: number) => mirror.items.get(id);
  const colour = (id: number) => {
    const found = of(id);
    return found ? `s7-${kindOf(found).toLowerCase()}` : "";
  };
</script>

{#snippet call(c: MirrorCall, id: number, go: () => void)}
  {@const other = of(id)}
  {#if other}
    <button type="button" class="row" onclick={() => ((open = ""), go())}>
      <span class="dot {colour(id)}"></span> {labelOf(other)}
      <small>{t("sieć {0}{1}", c.network, c.instance ? ` · ${c.instance}` : "")}</small>
    </button>
  {/if}
{/snippet}

<svelte:window
  onkeydown={(e) => {
    if (!e.altKey || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
    e.preventDefault();
    mirror.travel(e.key === "ArrowLeft");
  }}
/>

<nav class="way" aria-label={t("Hierarchia wywołań")}>
  <button type="button" class="tia-btn" disabled={!mirror.past.length} title={t("Wstecz (Alt+←)")} aria-label={t("Wstecz")} onclick={() => mirror.travel(true)}>
    <Icon name="chevron-left" size={13} />
  </button>
  <button type="button" class="tia-btn" disabled={!mirror.future.length} title={t("Dalej (Alt+→)")} aria-label={t("Dalej")} onclick={() => mirror.travel(false)}>
    <Icon name="chevron-right" size={13} />
  </button>
  <button type="button" class="tia-btn" disabled={!mirror.way.length} title={t("Do bloku, który wywołuje ten")} onclick={() => void mirror.leave()}>
    <Icon name="arrow-up" size={13} /> {t("W górę")}
  </button>
  <ol>
    {#each mirror.way as step, i (i)}
      {@const above = of(step.item)}
      <li>
        <button type="button" class={colour(step.item)} title={t("Wróć do sieci {0}", step.network)} onclick={() => void mirror.leave(i)}>
          {above ? labelOf(above) : "?"}
        </button>
        <small>{t("sieć {0}", step.network)}</small> ›
      </li>
    {/each}
    <li><strong class="s7-{kindOf(item).toLowerCase()}">{labelOf(item)}</strong></li>
  </ol>
  {#if up.length}
    <div class="menu">
      <button type="button" class="tia-btn" aria-expanded={open === "up"} onclick={() => (open = open === "up" ? "" : "up")}>{t("Wywoływany przez ({0})", up.length)}</button>
      {#if open === "up"}<div class="list">{#each up as c, i (i)}{@render call(c, c.from, () => void mirror.rise(c))}{/each}</div>{/if}
    </div>
  {/if}
  {#if down.length}
    <div class="menu">
      <button type="button" class="tia-btn" aria-expanded={open === "down"} onclick={() => (open = open === "down" ? "" : "down")}>{t("Wywołuje ({0})", down.length)}</button>
      {#if open === "down"}<div class="list">{#each down as c, i (i)}{@render call(c, c.to, () => void mirror.enter(c))}{/each}</div>{/if}
    </div>
  {/if}
</nav>

<style>
  .way {
    position: sticky;
    top: 0;
    z-index: 5;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    padding: 6px 16px;
    background: var(--bg-chrome);
    border-bottom: 1px solid var(--border);
    font-size: 12px;
  }
  ol {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li button {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }
  li button:hover {
    text-decoration: underline;
  }
  small {
    color: var(--text-muted);
  }
  .menu {
    position: relative;
  }
  .list {
    position: absolute;
    right: 0;
    top: 100%;
    z-index: 6;
    min-width: 320px;
    max-height: 420px;
    overflow: auto;
    margin-top: 4px;
    padding: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    box-shadow: var(--shadow-lg);
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    width: 100%;
    padding: 5px 8px;
    border: 0;
    border-radius: 5px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .row small {
    margin-left: auto;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .dot {
    width: 9px;
    height: 9px;
    border-radius: 2px;
    background: currentColor;
  }
</style>
