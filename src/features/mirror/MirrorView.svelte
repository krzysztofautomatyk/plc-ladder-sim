<script lang="ts">
  /** What is open of the imported project. */
  import BlockView from "./BlockView.svelte";
  import DeviceView from "./DeviceView.svelte";
  import { mirror } from "./mirror.svelte";
  import NetworkView from "./NetworkView.svelte";
  import TopologyView from "./TopologyView.svelte";

  const active = $derived(mirror.active);
</script>

<div class="lad-paper">
  {#if !mirror.index}
    <p class="none">{mirror.error || "Wczytywanie importu z TIA Portal…"}</p>
  {:else if active === "net"}<NetworkView />
  {:else if active === "topology"}<TopologyView />
  {:else if active.startsWith("dev:")}<DeviceView name={active.slice(4)} />
  {:else if active.startsWith("item:")}
    {#key active}<BlockView id={Number(active.slice(5))} />{/key}
  {:else}<p class="none">Wybierz coś w drzewie projektu.</p>{/if}
</div>

<style>
  .none {
    padding: 16px;
    color: var(--text-muted);
  }
</style>
