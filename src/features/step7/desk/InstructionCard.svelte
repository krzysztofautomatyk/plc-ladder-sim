<script lang="ts">
  /** The instructions beside the networks: drag one to its place, or click it to put it at the cursor. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { mirror } from "../../mirror/mirror.svelte";
  import { callPart } from "../model/edit";
  import type { Desk } from "./desk.svelte";
  import { drag } from "./drag.svelte";
  import { blocks, instructions, signOf } from "./palette";

  let { desk, ladder, own }: { desk: Desk; ladder: boolean; /** The open block does not call itself. */ own: string } = $props();
  let search = $state("");
  const wanted = $derived(search.trim());
  const found = $derived(instructions(ladder, search));
  const groups = $derived([...new Set(found.map((i) => i.group))].map((name) => ({ name, all: found.filter((i) => i.group === name) })));
  const calls = $derived(blocks(search).filter((b) => b.name !== own));

  /** What an instruction does stands beside the panel, where it covers no other one. */
  let tip = $state<{ text: string; x: number; y: number } | null>(null);
  function tell(e: Event & { currentTarget: HTMLElement }, text: string) {
    const row = e.currentTarget.getBoundingClientRect();
    const card = e.currentTarget.closest(".card")!.getBoundingClientRect();
    tip = { text, x: window.innerWidth - card.left + 8, y: row.top };
  }

  async function call(id: number) {
    await mirror.load(id);
    const item = mirror.item(id);
    const sheet = desk.sheet();
    if (!sheet) return void desk.insert(instructions(ladder)[0]!);
    if (item) void desk.put(sheet, callPart(sheet.graph(), item));
  }
</script>

<aside class="card" aria-label={t("Instrukcje")}>
  <label class="find"><Icon name="search" size={16} /><input type="search" placeholder={t("Instrukcja albo blok…")} aria-label={t("Szukaj instrukcji")} bind:value={search} /></label>
  <div class="list">
    {#each groups as g, i (g.name)}
      <details open={!!wanted || i < 2}>
        <summary>{g.name}</summary>
        {#each g.all as what (what.title)}
          {@const { sign, name } = signOf(what, ladder)}
          <button type="button" data-instruction={what.title} aria-label="{what.title}. {what.about}" onpointerenter={(e) => tell(e, `${what.title}: ${what.about}`)} onpointerleave={() => (tip = null)} onfocus={(e) => e.currentTarget.matches(":focus-visible") && tell(e, `${what.title}: ${what.about}`)} onblur={() => (tip = null)} onpointerdown={(e) => drag.press(e, { kind: "instruction", what }, what.title)} onclick={() => !drag.justNow && void desk.pick(what)}>
            <b>{sign}</b><span>{name || what.about}</span>{#if name}<small>{what.about}</small>{/if}
          </button>
        {/each}
      </details>
    {/each}
    {#if calls.length}
      <details open={!!wanted}>
        <summary>{t("Bloki projektu")}</summary>
        {#each calls as b (b.id)}
          <button type="button" class="s7-{b.class?.toLowerCase()}" title={t("Przeciągnij do sieci, aby wywołać blok")} onpointerdown={(e) => { void mirror.load(b.id); drag.press(e, { kind: "block", id: b.id }, b.name); }} onclick={() => !drag.justNow && void call(b.id)}>
            <b class="block">{b.name}</b><small class="number">{b.class}{b.number}</small>
          </button>
        {/each}
      </details>
    {/if}
    {#if !found.length && !calls.length}<p>{t("Nic takiego nie ma.")}</p>{/if}
  </div>
</aside>
{#if tip && !drag.load}<div class="tip" role="tooltip" style:right="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--bg-card);
    font-size: 14px;
    container-type: inline-size;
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
    gap: 10px;
    align-items: center;
    width: 100%;
    height: 28px;
    padding: 0 10px 0 22px;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    white-space: nowrap;
    cursor: grab;
    touch-action: none;
  }
  button:hover,
  button:focus-visible {
    background: var(--accent-soft);
  }
  b {
    flex: 0 0 84px;
    overflow: hidden;
    color: var(--accent-text);
    font-family: var(--font-mono);
    font-size: 13px;
    font-weight: 600;
    text-overflow: ellipsis;
  }
  b.block {
    flex: 1;
    min-width: 0;
    color: inherit;
  }
  span {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    display: none;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
  }
  small.number {
    display: block;
    flex: none;
  }
  /* With room for it the description stands in the same line. */
  @container (min-width: 440px) {
    small {
      display: block;
    }
    button:not(:has(.block)) span:not(:last-child) {
      flex: 0 0 170px;
    }
  }
  .tip {
    position: fixed;
    z-index: 1200;
    max-width: 320px;
    padding: 5px 10px;
    border: 1px solid var(--border-strong);
    background: var(--bg-card);
    box-shadow: var(--shadow-md);
    color: var(--text);
    font-size: 13px;
    pointer-events: none;
  }
  p {
    padding: 0 12px;
    color: var(--text-muted);
  }
</style>
