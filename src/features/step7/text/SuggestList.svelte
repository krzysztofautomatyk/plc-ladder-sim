<script lang="ts">
  /** The list at the caret, or the parameters of the call that is being written. It floats over the window. */
  import { portal } from "../../../shared/lib/portal";
  import { t } from "../../../shared/i18n/index.svelte";
  import type { Hint, Row } from "./suggest";

  let { id, rows, at, hint, left, top, height, take }: {
    id: string;
    rows: Row[];
    at: number;
    hint: Hint | null;
    left: number;
    /** Under the line of the caret, in the window. */
    top: number;
    /** Of a line. */
    height: number;
    take: (row: Row) => void;
  } = $props();
  const SIGNS: Record<Row["kind"], string> = { word: "abc", snippet: "▭", function: "ƒ", name: "x", block: "▤" };
  let list = $state<HTMLUListElement>();
  let box = $state({ width: 0, height: 0 });
  /** Above the line when there is no room below it, and never past the right edge. */
  const place = $derived({
    left: Math.max(4, Math.min(left, window.innerWidth - box.width - 8)),
    top: top + box.height > window.innerHeight - 4 && top - height - box.height > 0 ? top - height - box.height : top,
  });
  // Not `scrollIntoView`: that would move the page and the code as well.
  $effect(() => {
    const row = list?.children[at] as HTMLElement | undefined;
    if (!list || !row) return;
    if (row.offsetTop < list.scrollTop) list.scrollTop = row.offsetTop;
    else if (row.offsetTop + row.offsetHeight > list.scrollTop + list.clientHeight) list.scrollTop = row.offsetTop + row.offsetHeight - list.clientHeight;
  });
</script>

{#if rows.length}
  <ul class="names" use:portal {id} bind:this={list} role="listbox" aria-label={t("Podpowiedzi")} style:left="{place.left}px" style:top="{place.top}px" bind:offsetWidth={box.width} bind:offsetHeight={box.height}>
    {#each rows as r, i (`${r.kind}|${r.text}|${i}`)}
      <li id="{id}-{i}" role="option" aria-selected={i === at} class:on={i === at} onpointerdown={(e) => { e.preventDefault(); take(r); }}><i class="s-{r.kind}" aria-hidden="true">{SIGNS[r.kind]}</i><span>{r.text}</span><small>{r.note}</small></li>
    {/each}
  </ul>
{:else if hint}
  <div class="hint" data-hint use:portal style:left="{place.left}px" style:top="{place.top}px" bind:offsetWidth={box.width} bind:offsetHeight={box.height} style:line-height="{height}px">
    <code>{hint.name}(</code>{#each hint.params as p, i (i)}{#if i}<code>, </code>{/if}<code class:now={i === hint.now}>{p}</code>{/each}<code>)</code>
    {#if hint.about}<small>{hint.about}</small>{/if}
  </div>
{/if}

<style>
  .names,
  .hint {
    font-family: var(--font-mono);
    font-size: 14px;
    line-height: 21px;
    position: fixed;
    z-index: 1200;
    margin: 0;
    border: 1px solid var(--accent);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
  }
  .names {
    min-width: 280px;
    max-width: 560px;
    max-height: 300px;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .hint {
    padding: 1px 8px;
    border-color: var(--border);
    white-space: nowrap;
    pointer-events: none;
  }
  .hint code {
    font: inherit;
    color: var(--text-muted);
  }
  .hint .now {
    color: var(--text-strong);
    font-weight: 600;
    text-decoration: underline;
  }
  .hint small {
    margin-left: 12px;
  }
  li {
    display: flex;
    gap: 10px;
    padding: 1px 8px;
    cursor: pointer;
  }
  li:hover,
  .on {
    background: var(--accent-soft);
  }
  li i {
    flex: none;
    width: 26px;
    color: var(--text-muted);
    font-size: 12px;
    font-style: normal;
    text-align: center;
  }
  .s-function,
  .s-block {
    color: var(--purple);
  }
  .s-snippet {
    color: var(--accent-text);
  }
  li span {
    white-space: nowrap;
  }
  small {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li small {
    margin-left: auto;
  }
</style>
