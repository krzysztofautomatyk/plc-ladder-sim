<script lang="ts">
  /** All places of the marked variable, in the whole program. */
  import { kindOf, labelOf, mirror } from "./mirror.svelte";

  const ACCESS = { R: "odczyt", W: "zapis", RW: "odczyt i zapis", "": "w tekście" };
  const local = $derived(mirror.selected.startsWith("#"));
  const block = $derived(mirror.selected.match(/^"([^"]+)"/)?.[1] ?? "");
  const groups = $derived.by(() => {
    const all = new Map<number, NonNullable<typeof mirror.uses>>();
    for (const u of mirror.uses ?? []) all.set(u.item, [...(all.get(u.item) ?? []), u]);
    // The open block first.
    return [...all].sort(([a], [b]) => Number(b === mirror.current) - Number(a === mirror.current));
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && mirror.selected && !(e.target as HTMLElement)?.closest?.("input, dialog")) mirror.select("");
  }}
/>

{#if mirror.selected}
  <aside aria-label="Miejsca zaznaczonej zmiennej">
    <header>
      <code>{mirror.selected}</code>
      <span>{mirror.uses ? `${mirror.uses.length} ${mirror.uses.length === 1 ? "miejsce" : "miejsc"}${local ? " w tym bloku" : " w programie"}` : "Szukanie…"}</span>
      {#if block && mirror.byName.has(block.toLowerCase())}
        <button type="button" class="tia-btn" onclick={() => mirror.goTo(block)}>Otwórz {block}</button>
      {/if}
      <button type="button" class="tia-btn" aria-label="Odznacz" title="Odznacz (Esc)" onclick={() => mirror.select("")}>×</button>
    </header>
    <div class="scroll">
      {#each groups as [id, uses] (id)}
        {@const item = mirror.items.get(id)}
        {#if item}
          <section>
            <strong class="s7-{kindOf(item).toLowerCase()}">{labelOf(item)}</strong>
            {#each uses as u, i (i)}
              <button type="button" onclick={() => mirror.visit(u)}>sieć {u.network} <b class:write={u.access.includes("W")}>{ACCESS[u.access]}</b> {u.at}</button>
            {/each}
          </section>
        {/if}
      {/each}
    </div>
  </aside>
{/if}

<style>
  aside {
    position: sticky;
    bottom: 0;
    z-index: 5;
    background: var(--bg-card);
    border-top: 2px solid var(--s7-mark);
    box-shadow: var(--shadow-md);
    font-size: 12px;
  }
  header {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 6px 16px;
  }
  header code {
    padding: 2px 7px;
    border-radius: 4px;
    background: var(--s7-mark);
    color: var(--s7-mark-text);
    font-family: var(--font-mono);
    font-weight: 700;
  }
  header span {
    flex: 1;
    color: var(--text-muted);
  }
  .scroll {
    max-height: 170px;
    overflow: auto;
    padding: 0 16px 10px;
  }
  section {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    align-items: center;
    padding: 4px 0;
    border-top: 1px solid var(--border-subtle);
  }
  section strong {
    min-width: 210px;
  }
  section button {
    padding: 2px 8px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg-card-2);
    color: inherit;
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
  }
  section button:hover {
    border-color: var(--accent);
  }
  b {
    font-weight: 600;
    color: var(--green-text);
  }
  .write {
    color: var(--red-text);
  }
</style>
