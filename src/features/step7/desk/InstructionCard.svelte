<script lang="ts">
  /** The instructions beside the networks: drag one to its place, or click it to put it at the cursor. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { mirror } from "../../mirror/mirror.svelte";
  import { callPart } from "../model/edit";
  import type { Desk } from "./desk.svelte";
  import { drag } from "./drag.svelte";
  import { blocks, instructions } from "./palette";

  let { desk, ladder, own }: { desk: Desk; ladder: boolean; /** The open block does not call itself. */ own: string } = $props();
  let search = $state("");
  const wanted = $derived(search.trim());
  const found = $derived(instructions(ladder, search));
  const groups = $derived([...new Set(found.map((i) => i.group))].map((name) => ({ name, all: found.filter((i) => i.group === name) })));
  const calls = $derived(blocks(search).filter((b) => b.name !== own));

  async function call(id: number) {
    await mirror.load(id);
    const item = mirror.item(id);
    const sheet = desk.sheet();
    if (!sheet) return void desk.insert(instructions(ladder)[0]!);
    if (item) void desk.put(sheet, callPart(sheet.graph(), item));
  }
</script>

<aside class="card" aria-label={t("Instrukcje")}>
  <h2>{t("Instrukcje")}</h2>
  <label class="find"><Icon name="search" size={16} /><input type="search" placeholder={t("Instrukcja albo blok…")} aria-label={t("Szukaj instrukcji")} bind:value={search} /></label>
  <div class="list">
    {#each groups as g, i (g.name)}
      <details open={!!wanted || i < 2}>
        <summary>{g.name}</summary>
        {#each g.all as what (what.title)}
          <button type="button" data-instruction={what.title} title={t("{0}. Przeciągnij do sieci albo kliknij.", what.about)} onpointerdown={(e) => drag.press(e, { kind: "instruction", what }, what.title)} onclick={() => !drag.justNow && void desk.insert(what)}>
            <b>{what.title}</b><small>{what.about}</small>
          </button>
        {/each}
      </details>
    {/each}
    {#if calls.length}
      <details open={!!wanted}>
        <summary>{t("Bloki projektu")}</summary>
        {#each calls as b (b.id)}
          <button type="button" class="s7-{b.class?.toLowerCase()}" title={t("Przeciągnij do sieci, aby wywołać blok")} onpointerdown={(e) => { void mirror.load(b.id); drag.press(e, { kind: "block", id: b.id }, b.name); }} onclick={() => !drag.justNow && void call(b.id)}>
            <b>{b.name}</b><small>{b.class}{b.number}</small>
          </button>
        {/each}
      </details>
    {/if}
    {#if !found.length && !calls.length}<p>{t("Nic takiego nie ma.")}</p>{/if}
  </div>
</aside>

<style>
  .card {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-left: 1px solid var(--border);
    background: var(--bg-card);
    font-size: 14px;
  }
  h2 {
    margin: 0;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card-2);
    font-size: 14px;
  }
  .find {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 6px 10px;
  }
  .find input {
    flex: 1;
    min-width: 0;
  }
  .list {
    flex: 1;
    overflow-y: auto;
    padding-bottom: 12px;
  }
  summary {
    padding: 5px 10px;
    font-weight: 600;
    cursor: pointer;
  }
  button {
    display: flex;
    gap: 8px;
    align-items: baseline;
    width: 100%;
    padding: 3px 10px 3px 24px;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: grab;
    touch-action: none;
  }
  button:hover,
  button:focus-visible {
    background: var(--accent-soft);
  }
  b {
    flex: none;
    max-width: 60%;
    font-weight: 500;
  }
  small {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    padding: 0 12px;
    color: var(--text-muted);
  }
</style>
