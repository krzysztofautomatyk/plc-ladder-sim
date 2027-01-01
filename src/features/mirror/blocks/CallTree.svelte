<script lang="ts">
  /** The call structure of TIA Portal: from the OBs down. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Self from "./CallTree.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { kindOf, labelOf, mirror, type Step, placeName } from "../mirror.svelte";

  let { of, way = [] }: { of: number; way?: Step[] } = $props();
  let open = $state<Record<number, boolean>>({});
  const calls = $derived(mirror.callees.get(of) ?? []);
  /** A block that is on the way already would never end. */
  const loops = (id: number) => id === of || way.some((s) => s.item === id);

  async function go(i: number) {
    mirror.way = way;
    await mirror.enter(calls[i]!);
  }
</script>

<ul>
  {#each calls as c, i (i)}
    {@const item = mirror.items.get(c.to)}
    {#if item}
      {@const more = !!mirror.callees.get(c.to)?.length && !loops(c.to)}
      <li>
        <button type="button" class="fold" class:none={!more} aria-label={t("Rozwiń")} aria-expanded={!!open[i]} onclick={() => (open = { ...open, [i]: !open[i] })}>
          <span class:shut={!open[i]}><Icon name="chevron-down" size={12} /></span>
        </button>
        <button type="button" class="block s7-{kindOf(item).toLowerCase()}" onclick={() => void go(i)}>{labelOf(item)}</button>
        <small>{`${placeName(c.network)}${c.instance ? ` · ${c.instance}` : ""}${loops(c.to) ? t(" · rekurencja") : ""}`}</small>
        {#if open[i] && more}<Self of={c.to} way={[...way, { item: of, network: c.network, part: c.part }]} />{/if}
      </li>
    {/if}
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0 0 0 20px;
    list-style: none;
  }
  li {
    padding: 2px 0;
  }
  button {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }
  .fold {
    color: var(--text-muted);
  }
  .fold span {
    display: inline-flex;
  }
  .none {
    visibility: hidden;
  }
  .shut {
    transform: rotate(-90deg);
  }
  .block {
    font-weight: 600;
  }
  .block:hover {
    text-decoration: underline;
  }
  small {
    margin-left: 8px;
    color: var(--text-muted);
  }
</style>
