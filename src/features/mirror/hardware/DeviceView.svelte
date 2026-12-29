<script lang="ts">
  /** One device: its modules, addresses, interfaces and cables. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import DevicePicture from "./DevicePicture.svelte";
  import { addressText, KINDS, orderOf, parts } from "./hardware";
  import { tick } from "svelte";
  import { channelRows, isAnalog, moduleName } from "./io";
  import { s7 } from "../../sim7/s7.svelte";
  import SimValue from "../../sim7/SimValue.svelte";
  import { mirror } from "../mirror.svelte";
  import { readable, sameSettings } from "../blocks/parameters";
  import Rail from "../blocks/Rail.svelte";

  let { name }: { name: string } = $props();
  const facts = $derived(mirror.devices.find((d) => d.name === name));
  const rows = $derived(facts ? [...parts(facts.device.items)] : []);
  /** What hangs on the rail; a panel or a drive has nothing to show there. */
  const rail = $derived(
    facts && (facts.kind === "io" || facts.kind === "plc")
      ? facts.device.items.filter((i) => !/Rack|590-1/i.test(`${i.type} ${i.name}`) && i.position < 1000).sort((a, b) => a.position - b.position)
      : [],
  );
  const chosen = $derived(mirror.module && rows.some((r) => r.item === mirror.module) ? mirror.module : null);
  const channels = $derived(chosen ? channelRows(chosen, mirror.io) : []);
  /** The CPU itself has no channels, but tags of its own in the clock byte and system byte. */
  const own = $derived((chosen ? [chosen] : facts?.kind === "plc" ? rows.map((r) => r.item) : []).flatMap((item) => mirror.cpuTags(item)));
  /** Inputs and outputs of the simulated CPU, also those without a tag. */
  const sim = $derived(s7.on);
  $effect(() => {
    if (sim) return s7.want([...channels.map((c) => c.address), ...own.map((use) => `"${use.tag.name}"`)]);
  });
  // The input that one came for is brought into sight.
  $effect(() => {
    if (!mirror.channel || !channels.length) return;
    void tick().then(() => document.querySelector(".aim")?.scrollIntoView({ block: "center" }));
  });
  /** The chosen module with what is built into it, else the parts of the device that have something to tell. */
  const told = $derived((chosen ? [...parts([chosen])].map((p) => p.item) : rail.length > 1 ? [] : rows.map((r) => r.item)).map((item) => ({
    item,
    params: readable(item.params),
    channels: sameSettings((item.channels ?? []).map((c) => ({ ...c, params: readable(c.params) }))),
  })).filter((unit) => unit.params.length || unit.channels.length || unit.item.drive?.length));
  const label = (type: string | undefined) => (type && !/^\[.*\]$/.test(type) ? type.trim() : "");
</script>

{#if !facts}
  <p class="none">{t("Nie ma takiego urządzenia w imporcie.")}</p>
{:else}
  <div class="tia-page-header">
    <div>
      <h1>{facts.name} <span class="model">[{facts.model}]</span></h1>
      <p>{KINDS()[facts.kind].name}{facts.order && facts.order !== facts.model ? ` · ${facts.order}` : ""}{facts.device.comment ? ` · ${facts.device.comment}` : ""}</p>
    </div>
  </div>
  {#if rail.length > 1}<Rail modules={rail} {chosen} choose={(m) => {
      mirror.channel = "";
      mirror.module = mirror.module === m ? null : m;
    }} />
  {:else}<div class="front"><DevicePicture model={facts.picture} size={220} /></div>{/if}
  {#if chosen && channels.length}
    <section class="told">
      <h2>{t("Slot {0}: {1} [{2}]", chosen.position, chosen.name, moduleName({ device: "", item: chosen, slot: 0, area: "I", start: 0, bits: 0 }))}</h2>
      <table class="tia-table">
        <thead><tr><th>{t("Kanał")}</th><th>{t("Adres")}</th>{#if sim}<th>{t("Wartość teraz")}</th>{/if}<th>{t("Tag")}</th><th>{t("Typ")}</th><th>{t("Komentarz")}</th></tr></thead>
        <tbody>
          {#each channels as c (c.address)}
            <tr class:aim={c.address === mirror.channel} class:free={!c.tags.length}>
              <td>{c.channel}</td>
              <td><code>{c.address.replace("%", "")}</code></td>
              {#if sim}<td><SimValue name={c.address} /></td>{/if}
              <td>{#each c.tags as use (use.tag)}<button type="button" class="link block" title={t("Pokaż w tabeli tagów")} onclick={() => mirror.openTag(use.tag, use.item)}>{use.tag}</button>{:else}{t("wolny")}{/each}</td>
              <td>{c.tags[0]?.type ?? ""}</td>
              <td>{c.tags.map((use) => mirror.tr(use.comment)).filter(Boolean).join("; ")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
  {#if own.length}
    <section class="told">
      <h2>{t("IO tags")}</h2>
      <table class="tia-table">
        <thead><tr><th>{t("Name")}</th><th>{t("Type")}</th><th>{t("Address")}</th>{#if sim}<th>{t("Wartość teraz")}</th>{/if}<th>{t("Tag table")}</th><th>{t("Comment")}</th></tr></thead>
        <tbody>
          {#each own as use (use.tag.name)}
            <tr>
              <td><button type="button" class="link" title={t("Pokaż w tabeli tagów")} onclick={() => mirror.openTag(use.tag.name, use.item)}>{use.tag.name}</button></td>
              <td>{use.tag.type}</td>
              <td><code>{use.tag.address}</code></td>
              {#if sim}<td><SimValue name={`"${use.tag.name}"`} /></td>{/if}
              <td>{use.table}</td>
              <td>{mirror.tr(use.tag.comment)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
  {#if chosen && !told.length && !channels.length}<p class="none pad">{t("Moduł {0} nie ma parametrów w tym imporcie.", chosen.name)}</p>{/if}
  {#each told as unit, i (i)}
    <section class="told">
      <h2>{unit.item.builtIn && chosen ? t("Ustawienia {0}", unit.item.name) : unit.item.name}</h2>
      {#if unit.item.drive?.length}
        <table class="tia-table">
          <thead><tr><th>{t("Parametr")}</th><th>{t("Opis")}</th><th>{t("Wartość")}</th><th>{t("Jednostka")}</th></tr></thead>
          <tbody>{#each unit.item.drive as p, n (n)}<tr><td><code>{p.name}</code></td><td>{p.text}</td><td>{p.value}</td><td>{p.unit}</td></tr>{/each}</tbody>
        </table>
      {/if}
      {#if unit.params.length}
        <dl>{#each unit.params as p (p.key)}<div title={p.key}><dt>{p.name}</dt><dd>{p.value}</dd></div>{/each}</dl>
      {/if}
      {#each unit.channels as c, n (n)}
        <h3>{t("{0}, kanał {1}", c.io === "Input" ? t("Wejścia") : t("Wyjścia"), c.channels)}</h3>
        <dl>{#each c.params as p (p.key)}<div title={p.key}><dt>{p.name}</dt><dd>{p.value}</dd></div>{/each}</dl>
      {/each}
    </section>
  {/each}
  <div class="tia-table-wrap">
    {#if facts.nodes.length}
      <h2>{t("Interfejsy")}</h2>
      <table class="tia-table">
        <thead><tr><th>{t("Interfejs")}</th><th>{t("Podsieć")}</th><th>{t("Adres")}</th><th>{t("Maska")}</th><th>{t("Router")}</th><th>{t("Nazwa PROFINET")}</th></tr></thead>
        <tbody>
          {#each facts.nodes as n, i (i)}
            <tr><td>{n.name}</td><td>{n.subnet || "—"}</td><td><code>{n.address}</code></td><td><code>{n.mask}</code></td><td><code>{n.router}</code></td><td><code>{n.pnName}</code></td></tr>
          {/each}
        </tbody>
      </table>
      {#if facts.controls.length || facts.belongsTo.length}
        <p class="note">
          {#if facts.controls.length}{t("Kontroler systemu: {0}.", facts.controls.join(", "))} {/if}
          {#if facts.belongsTo.length}{t("Przypisane do: {0}.", facts.belongsTo.join(", "))}{/if}
        </p>
      {/if}
    {/if}
    {#if facts.cables.length}
      <h2>{t("Połączenia portów")}</h2>
      <table class="tia-table">
        <thead><tr><th>{t("Port")}</th><th>{t("Urządzenie")}</th><th>{t("Port po drugiej stronie")}</th></tr></thead>
        <tbody>
          {#each facts.cables as c, i (i)}
            <tr><td>{c.port}</td><td><button type="button" class="link" onclick={() => mirror.openDevice(c.device)}>{c.device}</button></td><td>{c.to}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <h2>{t("Moduły")}</h2>
    <table class="tia-table">
      <thead><tr><th>{t("Moduł")}</th><th>{t("Slot")}</th><th>{t("Adres I")}</th><th>{t("Adres Q")}</th><th>{t("Typ")}</th><th>{t("Numer katalogowy")}</th></tr></thead>
      <tbody>
        {#each rows as { item, depth }, i (i)}
          <tr class:inner={item.builtIn} class:picked={chosen === item} onclick={() => (mirror.module = item)}>
            <td style:padding-left="{10 + depth * 16}px">{#if item.software}<Icon name="cpu" size={12} />{/if} {item.name.trim() || "—"}</td>
            <td>{item.position < 1000 ? item.position : ""}</td>
            <td><code>{(item.addresses ?? []).filter((a) => a.io === "Input").map((a) => addressText(a, isAnalog(item))).filter(Boolean).join(", ")}</code></td>
            <td><code>{(item.addresses ?? []).filter((a) => a.io === "Output").map((a) => addressText(a, isAnalog(item))).filter(Boolean).join(", ")}</code></td>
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
  .aim td {
    background: var(--s7-mark) !important;
    color: var(--s7-mark-text);
    font-weight: 700;
  }
  .aim .link {
    color: inherit;
  }
  .free td {
    color: var(--text-faint);
  }
  .block {
    display: block;
  }
  .picked td {
    background: var(--accent-soft);
  }
  .told {
    margin: 12px 16px;
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-card);
    font-size: 12px;
  }
  .pad {
    padding: 0 16px;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 2px 18px;
    margin: 0 0 8px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    border-bottom: 1px solid var(--border-subtle);
    padding: 2px 0;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  h3 {
    margin: 8px 0 4px;
    font-size: 12px;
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
