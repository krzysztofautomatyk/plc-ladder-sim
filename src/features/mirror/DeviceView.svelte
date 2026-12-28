<script lang="ts">
  /** One device: its modules, addresses, interfaces and cables. */
  import Icon from "../../shared/components/Icon.svelte";
  import DevicePicture from "./DevicePicture.svelte";
  import { addressText, KINDS, orderOf, parts } from "./hardware";
  import { tick } from "svelte";
  import { channelRows, isAnalog, moduleName } from "./io";
  import { s7 } from "../sim7/s7.svelte";
  import SimValue from "../sim7/SimValue.svelte";
  import { mirror } from "./mirror.svelte";
  import { readable, sameSettings } from "./parameters";
  import Rail from "./Rail.svelte";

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
    if (sim) return s7.want([...channels.map((c) => c.address), ...own.map((t) => `"${t.tag.name}"`)]);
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
  })).filter((t) => t.params.length || t.channels.length || t.item.drive?.length));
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
  {#if rail.length > 1}<Rail modules={rail} {chosen} choose={(m) => {
      mirror.channel = "";
      mirror.module = mirror.module === m ? null : m;
    }} />
  {:else}<div class="front"><DevicePicture model={facts.picture} size={220} /></div>{/if}
  {#if chosen && channels.length}
    <section class="told">
      <h2>Slot {chosen.position}: {chosen.name} [{moduleName({ device: "", item: chosen, slot: 0, area: "I", start: 0, bits: 0 })}]</h2>
      <table class="tia-table">
        <thead><tr><th>Kanał</th><th>Adres</th>{#if sim}<th>Wartość teraz</th>{/if}<th>Tag</th><th>Typ</th><th>Komentarz</th></tr></thead>
        <tbody>
          {#each channels as c (c.address)}
            <tr class:aim={c.address === mirror.channel} class:free={!c.tags.length}>
              <td>{c.channel}</td>
              <td><code>{c.address.replace("%", "")}</code></td>
              {#if sim}<td><SimValue name={c.address} /></td>{/if}
              <td>{#each c.tags as t (t.tag)}<button type="button" class="link block" title="Pokaż w tabeli tagów" onclick={() => mirror.openTag(t.tag, t.item)}>{t.tag}</button>{:else}wolny{/each}</td>
              <td>{c.tags[0]?.type ?? ""}</td>
              <td>{c.tags.map((t) => mirror.tr(t.comment)).filter(Boolean).join("; ")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
  {#if own.length}
    <section class="told">
      <h2>IO tags</h2>
      <table class="tia-table">
        <thead><tr><th>Name</th><th>Type</th><th>Address</th>{#if sim}<th>Wartość teraz</th>{/if}<th>Tag table</th><th>Comment</th></tr></thead>
        <tbody>
          {#each own as t (t.tag.name)}
            <tr>
              <td><button type="button" class="link" title="Pokaż w tabeli tagów" onclick={() => mirror.openTag(t.tag.name, t.item)}>{t.tag.name}</button></td>
              <td>{t.tag.type}</td>
              <td><code>{t.tag.address}</code></td>
              {#if sim}<td><SimValue name={`"${t.tag.name}"`} /></td>{/if}
              <td>{t.table}</td>
              <td>{mirror.tr(t.tag.comment)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
  {#if chosen && !told.length && !channels.length}<p class="none pad">Moduł {chosen.name} nie ma parametrów w tym imporcie.</p>{/if}
  {#each told as t, i (i)}
    <section class="told">
      <h2>{t.item.builtIn && chosen ? `Ustawienia ${t.item.name}` : t.item.name}</h2>
      {#if t.item.drive?.length}
        <table class="tia-table">
          <thead><tr><th>Parametr</th><th>Opis</th><th>Wartość</th><th>Jednostka</th></tr></thead>
          <tbody>{#each t.item.drive as p, n (n)}<tr><td><code>{p.name}</code></td><td>{p.text}</td><td>{p.value}</td><td>{p.unit}</td></tr>{/each}</tbody>
        </table>
      {/if}
      {#if t.params.length}
        <dl>{#each t.params as p (p.key)}<div title={p.key}><dt>{p.name}</dt><dd>{p.value}</dd></div>{/each}</dl>
      {/if}
      {#each t.channels as c, n (n)}
        <h3>{c.io === "Input" ? "Wejścia" : "Wyjścia"}, kanał {c.channels}</h3>
        <dl>{#each c.params as p (p.key)}<div title={p.key}><dt>{p.name}</dt><dd>{p.value}</dd></div>{/each}</dl>
      {/each}
    </section>
  {/each}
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
