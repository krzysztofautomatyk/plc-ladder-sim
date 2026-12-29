<script lang="ts">
  /** All places of the marked variable, in the whole program. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { channelOf, moduleName, parseAddress } from "../hardware/io";
  import { kindOf, labelOf, mirror } from "../mirror.svelte";
  import { cell } from "../data/tables";

  const ACCESS = $derived({ R: t("odczyt"), W: t("zapis"), RW: t("odczyt i zapis"), "": t("w tekście") });
  const local = $derived(mirror.selected.startsWith("#"));
  const block = $derived(mirror.selected.match(/^"([^"]+)"/)?.[1] ?? "");
  const tag = $derived(mirror.tagOf(mirror.selected));
  const module = $derived(tag ? mirror.moduleAt(tag.address) : null);
  const panels = $derived(mirror.onPanels.filter((h) => h.kind !== "reference"));
  const others = $derived(mirror.onPanels.filter((h) => h.kind === "reference"));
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
  <aside aria-label={t("Miejsca zaznaczonej zmiennej")}>
    <header>
      <code>{mirror.selected}</code>
      <span>{mirror.uses ? `${mirror.uses.length} ${mirror.uses.length === 1 ? t("miejsce") : t("miejsc")}${local ? t(" w tym bloku") : t(" w programie")}` : t("Szukanie…")}</span>
      {#if block && mirror.byName.has(block.toLowerCase())}
        <button type="button" class="tia-btn" onclick={() => mirror.goTo(block)}>{t("Otwórz {0}", block)}</button>
      {/if}
      <button type="button" class="tia-btn" aria-label={t("Odznacz")} title={t("Odznacz (Esc)")} onclick={() => mirror.select("")}>×</button>
    </header>
    {#if tag}
      <p class="place">
        <b>{tag.address}</b> {tag.type}
        {#if module}
          {t("→ {0}, slot {1}, {2}, kanał {3}", module.device, module.slot, moduleName(module), channelOf(parseAddress(tag.address)!, module))}
          <button type="button" class="tia-btn" onclick={() => mirror.openModule(tag.address)}>{t("Pokaż moduł")}</button>
        {/if}
        <span>{mirror.tr(tag.comment)}</span>
      </p>
    {/if}
    <div class="scroll">
      {#each groups as [id, uses] (id)}
        {@const item = mirror.items.get(id)}
        {#if item}
          <section>
            <strong class="s7-{kindOf(item).toLowerCase()}">{labelOf(item)}</strong>
            {#each uses as u, i (i)}
              <button type="button" onclick={() => mirror.visit(u)}>{t("sieć {0}", u.network)} <b class:write={u.access.includes("W")}>{ACCESS[u.access]}</b> {u.at}</button>
            {/each}
          </section>
        {/if}
      {/each}
      {#if panels.length}
        <section>
          <strong>{t("Na panelach HMI")}</strong>
          {#each panels.slice(0, 200) as h, i (i)}
            {@const item = mirror.items.get(h.item)}
            {#if item}<button type="button" onclick={() => mirror.openItem(item)}>{h.more ? `${h.more}: ` : ""}{h.kind === "tag" ? t("zmienna") : t("ekran {0},", item.name)} <b>{h.text}</b></button>{/if}
          {/each}
        </section>
      {/if}
      {#if others.length}
        <section>
          <strong>{t("Tylko według TIA Portal")}</strong>
          {#each others.slice(0, 200) as h, i (i)}
            {@const item = mirror.items.get(h.item)}
            <button type="button" disabled={!item} title={h.more} onclick={() => mirror.openPlace({ item: h.item, network: h.network }, mirror.selected)}>{h.text}{h.network ? t(", sieć {0}", h.network) : ""} <b>{cell("references", 4, h.more.split(" ")[0] ?? "")}</b></button>
          {/each}
        </section>
      {/if}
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
  .place {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin: 0;
    padding: 0 16px 6px;
  }
  .place span {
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
