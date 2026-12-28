<script lang="ts">
  /** Members of an interface, a data block or a data type; structures open on a click. */
  import Self from "./MemberRows.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { mirror } from "./mirror.svelte";
  import type { MirrorMember } from "./types";

  let { members, depth = 0, path = "" }: { members: MirrorMember[]; depth?: number; path?: string } = $props();
  let open = $state<Record<string, boolean>>({});
  const typeName = (type: string) => type.match(/"([^"]+)"/)?.[1] ?? "";
</script>

{#each members as m, i (`${m.name}${i}`)}
  {@const inner = !!m.members?.length || !!m.elements?.length}
  <tr>
    <td style:padding-left="{10 + depth * 16}px">
      {#if inner}
        <button type="button" class="fold" aria-expanded={!!open[m.name]} onclick={() => (open = { ...open, [m.name]: !open[m.name] })}>
          <span class:shut={!open[m.name]}><Icon name="chevron-down" size={11} /></span>
          {m.name}
        </button>
      {:else}<span class="flat">{m.name}</span>{/if}
    </td>
    <td>
      {#if typeName(m.type) && mirror.byName.has(typeName(m.type).toLowerCase())}
        <button type="button" class="type" onclick={() => mirror.goTo(typeName(m.type))}>{m.type}</button>
      {:else}{m.type}{/if}
    </td>
    <td><code>{m.start ?? ""}</code></td>
    <td class="tick">{m.retain ? "✓" : ""}</td>
    <td class="tick">{m.no?.includes("a") ? "" : "✓"}</td>
    <td class="tick">{m.no?.includes("w") ? "" : "✓"}</td>
    <td class="tick">{m.no?.includes("v") ? "" : "✓"}</td>
    <td class="tick">{m.setpoint ? "✓" : ""}</td>
    <td>{m.comment ?? ""}</td>
  </tr>
  {#if open[m.name]}
    {#each m.elements ?? [] as [at, value] (at)}
      <tr class="element"><td style:padding-left="{42 + depth * 16}px">{m.name}[{at}]</td><td></td><td><code>{value}</code></td><td colspan="6"></td></tr>
    {/each}
    {#if m.members?.length}<Self members={m.members} depth={depth + 1} path={`${path}${m.name}.`} />{/if}
  {/if}
{/each}

<style>
  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .fold {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    font-weight: 600;
  }
  .fold span {
    display: inline-flex;
  }
  .shut {
    transform: rotate(-90deg);
  }
  .flat {
    padding-left: 16px;
  }
  .type {
    color: var(--accent-text);
  }
  .tick {
    text-align: center;
  }
  .element td {
    color: var(--text-muted);
  }
</style>
