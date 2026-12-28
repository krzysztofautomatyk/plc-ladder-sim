<script lang="ts">
  /** One device: its modules, addresses, interfaces and cables. */
  import Icon from "../../shared/components/Icon.svelte";
  import DevicePicture from "./DevicePicture.svelte";
  import { addressText, KINDS, orderOf, parts } from "./hardware";
  import { mirror } from "./mirror.svelte";

  let { name }: { name: string } = $props();
  const facts = $derived(mirror.devices.find((d) => d.name === name));
  const rows = $derived(facts ? [...parts(facts.device.items)] : []);
  const label = (type: string | undefined) => (type && !/^\[.*\]$/.test(type) ? type.trim() : "");
</script>

{#if !facts}
  <p class="none">Nie ma takiego urządzenia w imporcie.</p>
{:else}
  <div class="tia-page-header">
    <div>
      <h1>{facts.name} <span class="model">[{facts.model}]</span></h1>
      <p>{KINDS[facts.kind].name}{facts.order && facts.order !== facts.model ? ` · ${facts.order}` : ""}{facts.device.comment ? ` · ${facts.device.comment}` : ""}</p>
    </div>
  </div>
  <div class="front"><DevicePicture model={facts.picture} size={220} /></div>
  <div class="tia-table-wrap">
    {#if facts.nodes.length}
      <h2>Interfejsy</h2>
      <table class="tia-table">
        <thead><tr><th>Interfejs</th><th>Podsieć</th><th>Adres</th><th>Maska</th><th>Router</th><th>Nazwa PROFINET</th></tr></thead>
        <tbody>
          {#each facts.nodes as n, i (i)}
            <tr><td>{n.name}</td><td>{n.subnet || "—"}</td><td><code>{n.address}</code></td><td><code>{n.mask}</code></td><td><code>{n.router}</code></td><td><code>{n.pnName}</code></td></tr>
          {/each}
        </tbody>
      </table>
      {#if facts.controls.length || facts.belongsTo.length}
        <p class="note">
          {#if facts.controls.length}Kontroler systemu: {facts.controls.join(", ")}. {/if}
          {#if facts.belongsTo.length}Przypisane do: {facts.belongsTo.join(", ")}.{/if}
        </p>
      {/if}
    {/if}
    {#if facts.cables.length}
      <h2>Połączenia portów</h2>
      <table class="tia-table">
        <thead><tr><th>Port</th><th>Urządzenie</th><th>Port po drugiej stronie</th></tr></thead>
        <tbody>
          {#each facts.cables as c, i (i)}
            <tr><td>{c.port}</td><td><button type="button" class="link" onclick={() => mirror.openDevice(c.device)}>{c.device}</button></td><td>{c.to}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <h2>Moduły</h2>
    <table class="tia-table">
      <thead><tr><th>Moduł</th><th>Slot</th><th>Adres I</th><th>Adres Q</th><th>Typ</th><th>Numer katalogowy</th></tr></thead>
      <tbody>
        {#each rows as { item, depth }, i (i)}
          <tr class:inner={item.builtIn}>
            <td style:padding-left="{10 + depth * 16}px">{#if item.software}<Icon name="cpu" size={12} />{/if} {item.name.trim() || "—"}</td>
            <td>{item.position < 1000 ? item.position : ""}</td>
            <td><code>{(item.addresses ?? []).filter((a) => a.io === "Input").map(addressText).filter(Boolean).join(", ")}</code></td>
            <td><code>{(item.addresses ?? []).filter((a) => a.io === "Output").map(addressText).filter(Boolean).join(", ")}</code></td>
            <td>{label(item.typeName)}</td>
            <td><code>{orderOf(item.type)}</code></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  h2 {
    margin: 16px 0 8px;
    font-size: 13px;
  }
  h2:first-child {
    margin-top: 0;
  }
  .model {
    font-weight: 400;
    color: var(--text-muted);
  }
  .front:not(:empty) {
    padding: 14px 16px 0;
  }
  .inner td {
    color: var(--text-muted);
  }
  .note,
  .none {
    color: var(--text-muted);
    font-size: 12px;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    cursor: pointer;
  }
</style>
