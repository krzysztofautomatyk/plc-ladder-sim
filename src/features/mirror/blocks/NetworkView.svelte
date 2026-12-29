<script lang="ts">
  /** Subnets with everything that is connected to them: the network view of TIA Portal. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import DevicePicture from "../hardware/DevicePicture.svelte";
  import { KINDS, titleOf, type DeviceFacts } from "../hardware/hardware";
  import { mirror } from "../mirror.svelte";
  import { pictures } from "../hardware/pictures.svelte";

  let search = $state("");
  const wanted = $derived(search.trim().toLowerCase());
  const matches = (d: DeviceFacts) =>
    !wanted || `${d.name} ${d.model} ${d.order} ${d.nodes.map((n) => `${n.address} ${n.pnName}`).join(" ")}`.toLowerCase().includes(wanted);
  const RANK = ["plc", "pc", "hmi", "switch", "io", "drive", "other"];
  const subnets = $derived(
    (mirror.index?.subnets ?? []).map((net, i) => ({
      net,
      tone: ["green", "purple", "amber", "accent"][i % 4]!,
      devices: mirror.devices
        .filter((d) => d.nodes.some((n) => n.subnet === net.name) && matches(d))
        .sort((a, b) => RANK.indexOf(a.kind) - RANK.indexOf(b.kind) || a.name.localeCompare(b.name, undefined, { numeric: true })),
    })),
  );
  const alone = $derived(mirror.devices.filter((d) => !d.nodes.some((n) => n.subnet) && matches(d)));
</script>

{#snippet box(d: DeviceFacts, subnet: string)}
  {@const node = d.nodes.find((n) => n.subnet === subnet) ?? d.nodes[0]}
  <button type="button" class="device kind-{d.kind}" title="{titleOf(d)} · {KINDS()[d.kind].name}" onclick={() => mirror.openDevice(d.name)}>
    <span class="ico" class:drawn={pictures.of(d.picture)}>
      {#if pictures.of(d.picture)}<DevicePicture model={d.picture} size={50} />{:else}<Icon name={KINDS()[d.kind].icon} size={17} />{/if}
    </span>
    <strong>{d.name}</strong>
    <span class="model">[{d.model}]</span>
    <code>{node?.address ?? ""}</code>
  </button>
{/snippet}

<div class="tia-page-header">
  <div>
    <h1>{t("Devices & networks")}</h1>
    <p>{t("{0} urządzeń, {1} podsieci. Kliknij urządzenie, aby zobaczyć moduły, adresy i porty.", mirror.devices.length, mirror.index?.subnets?.length ?? 0)}</p>
  </div>
  <div class="tia-actions">
    <input type="search" placeholder={t("Nazwa, typ albo adres IP…")} aria-label={t("Szukaj urządzenia")} bind:value={search} />
  </div>
</div>
<div class="body">
  {#each subnets as { net, tone, devices } (net.name)}
    <section style:--net="var(--{tone})">
      <h2>
        <span class="line"></span>{net.name}
        <small>{net.type} {t("· {0} urządzeń{1}", devices.length, net.ioSystems.length ? ` · ${net.ioSystems.map((s) => `${s.name} (${s.number})`).join(", ")}` : "")}</small>
      </h2>
      <div class="devices">
        {#each devices as d (d.name)}{@render box(d, net.name)}{/each}
        {#if !devices.length}<p class="none">{t("Żadne urządzenie nie pasuje.")}</p>{/if}
      </div>
    </section>
  {/each}
  {#if alone.length}
    <section style:--net="var(--border-strong)">
      <h2>{t("Bez podsieci")} <small>{t("{0} urządzeń", alone.length)}</small></h2>
      <div class="devices">{#each alone as d (d.name)}{@render box(d, "")}{/each}</div>
    </section>
  {/if}
</div>

<style>
  input {
    width: 240px;
  }
  .body {
    padding: 14px 16px 24px;
    display: grid;
    gap: 22px;
  }
  h2 {
    margin: 0 0 10px;
    font-size: 13.5px;
    display: flex;
    gap: 10px;
    align-items: center;
  }
  h2 small {
    font-weight: 400;
    color: var(--text-muted);
  }
  .line {
    width: 34px;
    height: 4px;
    border-radius: 2px;
    background: var(--net);
  }
  .devices {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(214px, 1fr));
    column-gap: 12px;
    row-gap: 0;
  }
  /* Each box hangs on the line of its subnet, which runs on through the row. */
  .device {
    position: relative;
    margin: 18px 0 12px;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 1px 9px;
    align-items: center;
    padding: 8px 10px;
    text-align: left;
    font: inherit;
    color: inherit;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 7px;
    cursor: pointer;
  }
  .device::before {
    content: "";
    position: absolute;
    left: 24px;
    top: -18px;
    width: 3px;
    height: 17px;
    background: var(--net);
  }
  .device::after {
    content: "";
    position: absolute;
    left: -7px;
    right: -7px;
    top: -19px;
    height: 3px;
    background: var(--net);
  }
  .device:hover,
  .device:focus-visible {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .ico {
    grid-row: 1 / 4;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 6px;
    background: var(--bg-hover);
    color: var(--text-muted);
  }
  .device .ico.drawn {
    width: 54px;
    height: 54px;
    background: none;
  }
  .kind-plc .ico {
    background: var(--accent);
    color: var(--accent-contrast);
  }
  .kind-hmi .ico,
  .kind-pc .ico {
    background: var(--purple-soft);
    color: var(--purple);
  }
  .device strong,
  .model {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .model {
    color: var(--text-muted);
    font-size: 11px;
  }
  code {
    font-family: var(--font-mono);
    font-size: 11px;
    min-height: 14px;
  }
  .none {
    color: var(--text-muted);
  }
</style>
