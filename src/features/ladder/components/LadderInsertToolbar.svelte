<script lang="ts">
  /**
   * Instructions in groups. A click inserts after the selected element; dragging
   * shows where the instruction can go. The bar wraps, so nothing is cut off.
   */
  import type { ElementType } from "../elements/_shared/types";
  import { getRegistryEntry } from "../elements";
  import { COIL_TYPES, CONTACT_TYPES, COUNTER_TYPES, TIMER_TYPES, TYPE_NAMES } from "../lib/elementFields";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { shortcutFor } from "../lib/shortcuts";

  const drawn: { title: string; kinds: readonly ElementType[] }[] = [
    { title: "Styki", kinds: CONTACT_TYPES },
    { title: "Cewki", kinds: COIL_TYPES },
  ];
  const named: { title: string; kinds: readonly ElementType[] }[] = [
    { title: "Timery", kinds: TIMER_TYPES },
    { title: "Liczniki", kinds: COUNTER_TYPES },
    { title: "Obliczenia", kinds: ["math", "move", "compare"] },
  ];

  const TEXTS: Partial<Record<ElementType, string>> = { math: "MATH", move: "MOVE", compare: "CMP" };

  const ink = "var(--text)";
  const hint = (kind: ElementType) => {
    const key = shortcutFor(kind);
    return `${TYPE_NAMES[kind]}${key ? ` (klawisz ${key.toUpperCase()})` : ""}. Kliknij albo przeciągnij na schemat.`;
  };
</script>

{#snippet tool(kind: ElementType, text = "")}
  {@const entry = getRegistryEntry(kind)}
  {@const Glyph = entry.Glyph}
  {@const key = shortcutFor(kind)}
  <button
    type="button"
    class="tool"
    class:txt={!!text}
    title={hint(kind)}
    aria-label={TYPE_NAMES[kind]}
    onpointerdown={(e) => ladder.dragInstruction(e, kind)}
    onclick={() => ladder.insert(kind)}
  >
    {#if text}
      {text}
    {:else}
      <span class="g">
        <Glyph
          element={entry.def.create()}
          strokeIn={ink}
          strokeOut={ink}
          strokeBody={ink}
          fillCoil="none"
          sw={2.4}
          active={false}
        />
      </span>
    {/if}
    {#if key}<kbd>{key.toUpperCase()}</kbd>{/if}
  </button>
{/snippet}

<div class="ins-wrap">
<div class="ins-bar" role="toolbar" aria-label="Instrukcje">
  {#each drawn as g (g.title)}
    <div class="grp" role="group" aria-label={g.title}>
      <span class="cap">{g.title}</span>
      <div class="tools">
        {#each g.kinds as kind (kind)}{@render tool(kind)}{/each}
      </div>
    </div>
  {/each}

  <div class="grp" role="group" aria-label="Gałęzie">
    <span class="cap">Gałęzie</span>
    <div class="tools">
      <button
        type="button"
        class="tool txt"
        title="Dodaje gałąź równoległą do zaznaczonych elementów (klawisz O)"
        onclick={() => ladder.addBranch()}>Gałąź<kbd>O</kbd></button
      >
      <button
        type="button"
        class="tool txt"
        title="Wstawia gotowy blok: dwa styki równolegle"
        onclick={() => ladder.insertBlock()}>Blok</button
      >
      {@render tool("wire", "Przewód")}
    </div>
  </div>

  {#each named as g (g.title)}
    <div class="grp" role="group" aria-label={g.title}>
      <span class="cap">{g.title}</span>
      <div class="tools">
        {#each g.kinds as kind (kind)}{@render tool(kind, TEXTS[kind] ?? kind.toUpperCase())}{/each}
      </div>
    </div>
  {/each}

  <div class="grp" role="group" aria-label="Sieć">
    <span class="cap">Sieć</span>
    <div class="tools">
      <button
        type="button"
        class="tool txt"
        title="Wstawia nową sieć pod wybraną (klawisz N)"
        onclick={() => ladder.addNetwork("below")}>＋ Nowa<kbd>N</kbd></button
      >
      <button
        type="button"
        class="tool txt"
        title="Start/stop, miganie, dwie pompy na zmianę, licznik i sieci zapisane przez Ciebie (klawisz G)"
        onclick={() => ladder.openDialog("templates")}>Gotowe…<kbd>G</kbd></button
      >
    </div>
  </div>
</div>
</div>

<style>
  .ins-wrap {
    container-type: inline-size;
    flex-shrink: 0;
  }
  .ins-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 5px 0;
    padding: 4px 6px 5px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    z-index: 6;
    box-shadow: var(--shadow-sm);
  }
  .grp {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0 8px;
    border-right: 1px solid var(--border-subtle);
  }
  .grp:last-child {
    border-right: 0;
  }
  .cap {
    font-size: 10px;
    font-weight: 600;
    line-height: 1.2;
    color: var(--text-muted);
  }
  .tools {
    display: flex;
    gap: 3px;
  }
  .tool {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    height: 28px;
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg-card);
    color: var(--text);
    cursor: pointer;
    user-select: none;
    -webkit-user-select: none;
    touch-action: none;
  }
  .tool:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .tool:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .g {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 22px;
  }
  .g :global(svg) {
    width: 36px;
    height: 22px;
  }
  kbd {
    font-family: var(--font-mono);
    font-size: 9.5px;
    line-height: 1;
    color: var(--text-muted);
    background: var(--bg-card-2);
    border: 1px solid var(--border-subtle);
    border-bottom-width: 2px;
    border-radius: 3px;
    padding: 1px 3px;
  }
  /* Little room: the groups lose their names, not their instructions. */
  @container (max-width: 960px) {
    .cap,
    kbd {
      display: none;
    }
  }
  .tool.txt {
    font-size: 11.5px;
    font-weight: 700;
  }
</style>
