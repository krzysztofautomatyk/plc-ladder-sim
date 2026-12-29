<script lang="ts">
  /** The same network on both sides. Both halves scroll together, so what belongs together stays side by side. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import type { LadderElement, PlcProgramUnit, PlcSymbol } from "../../../shared/types";
  import LadderNetwork from "../../ladder/components/LadderNetwork.svelte";
  import type { Network, Row } from "./projects";
  import { rowName } from "./rowName";

  interface Props {
    row: Row;
    before: PlcProgramUnit | null;
    after: PlcProgramUnit | null;
    tagsBefore: PlcSymbol[];
    tagsAfter: PlcSymbol[];
  }
  let { row, before, after, tagsBefore, tagsAfter }: Props = $props();

  let left = $state<HTMLElement>();
  let right = $state<HTMLElement>();
  let whole = $state<HTMLElement>();
  const follow = (from?: HTMLElement, to?: HTMLElement) => {
    if (from && to && to.scrollLeft !== from.scrollLeft) to.scrollLeft = from.scrollLeft;
  };

  /** Smaller than this, the texts cannot be read; a wider network is scrolled. */
  const SMALLEST = 0.6;
  let scale = $state(1);

  /** Both halves get the scale at which the wider network fits, so a change is not cut off at the edge. */
  function fit() {
    const halves = [left, right].filter((half) => half !== undefined);
    const sheets = halves.map((half) => half.querySelector<HTMLElement>(".sheet")).filter((sheet) => sheet !== null);
    for (const sheet of sheets) sheet.style.zoom = "1";
    const room = Math.min(...halves.map((half) => half.clientWidth / half.scrollWidth));
    scale = room > 0 && Number.isFinite(room) ? Math.max(SMALLEST, Math.min(1, Math.floor(room * 100) / 100)) : 1;
    for (const sheet of sheets) sheet.style.zoom = String(scale);
  }

  $effect(() => {
    void row;
    let width = 0;
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(fit);
    };
    const watcher = new ResizeObserver(() => {
      const now = left?.clientWidth ?? 0;
      if (now === width) return;
      width = now;
      // Not inside the observer: changing sizes there is reported as a loop.
      later();
    });
    for (const half of [left, right]) if (half) watcher.observe(half);
    // A row further down has no width of its own until the browser draws it.
    const drawn = whole;
    drawn?.addEventListener("contentvisibilityautostatechange", later);
    return () => {
      cancelAnimationFrame(frame);
      watcher.disconnect();
      drawn?.removeEventListener("contentvisibilityautostatechange", later);
    };
  });

  const labels = (unit: PlcProgramUnit | null, tags: PlcSymbol[]) => (id: string, el?: LadderElement) =>
    unit?.program.metadata[`lbl:${id}`] || (el ? plc.labelForElement(el, tags) : "");
</script>

{#snippet half(network: Network | null, unit: PlcProgramUnit | null, tags: PlcSymbol[], none: string)}
  {#if network}
    <div class="sheet">
      <LadderNetwork
        rung={network.rung}
        networkNo={network.number}
        selected={false}
        active={false}
        isElementActive={() => false}
        labelFor={labels(unit, tags)}
        marks={network.marks}
        metadata={unit?.program.metadata ?? {}}
      />
    </div>
    {#if !network.rung.enabled}<p class="off">{t("Sieć jest wyłączona.")}</p>{/if}
  {:else}
    <p class="none">{none}</p>
  {/if}
{/snippet}

<article bind:this={whole} class="row {row.kind}" data-scale={scale} data-kind={row.kind} aria-label={rowName(row)}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (a wide network is scrolled with the arrow keys) -->
  <div class="half before" class:empty={!row.before} bind:this={left} onscroll={() => follow(left, right)} role="group" tabindex="0" aria-label={t("Przed zmianą")}>
    {@render half(row.before, before, tagsBefore, t("Tej sieci tu nie było"))}
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (a wide network is scrolled with the arrow keys) -->
  <div class="half after" class:empty={!row.after} bind:this={right} onscroll={() => follow(right, left)} role="group" tabindex="0" aria-label={t("Po zmianie")}>
    {@render half(row.after, after, tagsAfter, t("Tej sieci już nie ma"))}
  </div>
  {#if row.notes.length}
    <ul>
      {#each row.notes as note, i (i)}<li>{note}</li>{/each}
    </ul>
  {/if}
</article>

<style>
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 0 8px;
    scroll-margin: 12px;
    content-visibility: auto;
    contain-intrinsic-size: auto 150px;
  }
  .half {
    overflow-x: auto;
    padding: 6px 0;
    border-left: 4px solid transparent;
    background: var(--bg-panel);
  }
  .sheet {
    box-sizing: border-box;
    width: max-content;
    min-width: 100%;
    padding: 0 6px;
  }
  .half :global(.net) {
    margin: 0;
  }
  .changed .before,
  .removed .before {
    border-left-color: var(--red);
    background: var(--red-soft);
  }
  .changed .after,
  .added .after {
    border-left-color: var(--green);
    background: var(--green-soft);
  }
  .moved .half {
    border-left-color: var(--amber);
    background: var(--amber-soft);
  }
  /* Hatched, as an empty place in a comparison usually is. */
  .half.empty {
    display: grid;
    place-items: center;
    background: repeating-linear-gradient(135deg, var(--bg-panel) 0 6px, var(--bg-hover) 6px 12px);
  }
  .none,
  .off {
    margin: 0;
    padding: 4px 10px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .none {
    background: var(--bg-panel);
  }
  ul {
    grid-column: 1 / -1;
    margin: 0;
    padding: 6px 12px 8px 28px;
    background: var(--bg-card);
    border-bottom: 1px solid var(--border-subtle);
    font-size: 12px;
    line-height: 1.6;
    user-select: text;
  }
</style>
