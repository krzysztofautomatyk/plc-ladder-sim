<script lang="ts">
  /** What is open of the imported project. */
  import BlockView from "./BlockView.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { saveProjectNow } from "../../app/projectActions";
  import DeviceView from "./DeviceView.svelte";
  import { labelOf, mirror } from "./mirror.svelte";
  import CallTree from "./CallTree.svelte";
  import GsdView from "./GsdView.svelte";
  import NetworkView from "./NetworkView.svelte";
  import PictureDefs from "./PictureDefs.svelte";
  import TopologyView from "./TopologyView.svelte";

  const active = $derived(mirror.active);
  const blocks = $derived((mirror.index?.cpus ?? []).flatMap((c) => c.items).filter((i) => i.kind === "block"));
  const roots = $derived(blocks.filter((i) => i.class === "OB").sort((a, b) => a.number - b.number));
  const refused = $derived(blocks.filter((i) => i.error).length);
</script>

<PictureDefs />
<div class="lad-paper">
  {#if mirror.fresh && mirror.index}
    <div class="done" role="status">
      <Icon name="check" size={18} />
      <div>
        <strong>Zaimportowano „{mirror.index.name}” do projektu „{plc.projectName}”</strong>
        <span>
          {mirror.devices.length} urządzeń, {blocks.length} bloków{refused ? `, z czego ${refused} bez zawartości (kłódka w drzewie)` : ""}. Wszystko
          jest w drzewie po lewej.
        </span>
      </div>
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => void saveProjectNow()}>Zapisz projekt…</button>
      <button type="button" class="tia-btn" onclick={() => mirror.open({ key: "net", label: "Devices & networks" })}>Urządzenia</button>
      <button type="button" class="tia-btn" onclick={() => mirror.open({ key: "topology", label: "Topology" })}>Topologia</button>
      <button type="button" class="tia-btn" aria-label="Zamknij" onclick={() => (mirror.fresh = false)}>×</button>
    </div>
  {/if}
  {#if !mirror.index}
    <p class="none">{mirror.error || "Wczytywanie importu z TIA Portal…"}</p>
  {:else if active === "net"}<NetworkView />
  {:else if active === "topology"}<TopologyView />
  {:else if active === "gsd"}<GsdView />
  {:else if active === "calls"}
    <div class="tia-page-header">
      <div>
        <h1>Call structure</h1>
        <p>Kto kogo wywołuje, od OB w dół. Kliknij blok, aby wejść do niego z całą ścieżką.</p>
      </div>
    </div>
    <div class="structure">
      {#each roots as ob (ob.id)}
        <div>
          <button type="button" class="s7-ob" onclick={() => mirror.openItem(ob)}>{labelOf(ob)}</button>
          <CallTree of={ob.id} />
        </div>
      {/each}
    </div>
  {:else if active.startsWith("dev:")}<DeviceView name={active.slice(4)} />
  {:else if active.startsWith("item:")}
    {#key active}<BlockView id={Number(active.slice(5))} />{/key}
  {:else}<p class="none">Wybierz coś w drzewie projektu.</p>{/if}
</div>

<style>
  .done {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    padding: 12px 16px;
    background: var(--green-soft);
    border-bottom: 1px solid var(--green);
    color: var(--green-text);
    font-size: 12.5px;
  }
  .done div {
    flex: 1;
    min-width: 260px;
    display: grid;
    gap: 2px;
  }
  .structure {
    padding: 12px 16px 24px;
    display: grid;
    gap: 10px;
    font-size: 12.5px;
  }
  .structure button {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }
  .none {
    padding: 16px;
    color: var(--text-muted);
  }
</style>
