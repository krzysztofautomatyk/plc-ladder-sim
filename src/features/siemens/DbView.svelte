<script lang="ts">
  /** A data block with the columns of TIA Portal. Every change counts at once. */
  import Icon from "../../shared/components/Icon.svelte";
  import type { DataType, PlcSymbol } from "../../shared/lib/types";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { readCounterCv, readCounterQ, readMemoryValue, readTimerEt, readTimerQ } from "../ladder/lib/memoryRead";
  import AccessCells from "./AccessCells.svelte";
  import BlockDialog from "./BlockDialog.svelte";
  import { accessOf, DATA_BLOCK, DB_SOURCE, memberName, membersOf, offsetText, parseValue, TYPES, valueText } from "./blocks";
  import { siemens } from "./siemens.svelte";
  import ValueCell from "./ValueCell.svelte";

  const block = $derived(siemens.blocks.find((b) => b.kind === "DB" && b.name === siemens.openDb));
  const tags = $derived(block ? membersOf(block.name, plc.symbols) : []);
  const standard = $derived(block?.name === DATA_BLOCK);
  const running = $derived(plc.status?.run_state === "run");
  const types = $derived(standard ? TYPES.filter((t) => t.id !== "bool") : TYPES);
  let changing = $state(false);

  /** Members that came from TIA Portal with a type the simulator does not have. */
  const foreign = $derived.by(() => {
    const xml = block && plc.mainProgram.program.metadata[`${DB_SOURCE}${block.name}`];
    if (!xml) return [];
    return [...xml.matchAll(/<Member ([^>]*plc-sim-skipped[^>]*)>/g)].map((m) => ({
      name: m[1]!.match(/Name="([^"]*)"/)?.[1] ?? "",
      type: (m[1]!.match(/Datatype="([^"]*)"/)?.[1] ?? "").replaceAll("&quot;", '"'),
    }));
  });

  const memory = $derived.by(() => {
    const of = block?.instance;
    if (!of) return [];
    const mem = plc.memory;
    return of.timer
      ? [
          { name: "ET", type: "Time", value: `T#${readTimerEt(mem, of.number)}ms`, about: "Czas, który upłynął" },
          { name: "Q", type: "Bool", value: readTimerQ(mem, of.number) ? "TRUE" : "FALSE", about: "Wyjście timera" },
        ]
      : [
          { name: "CV", type: "Int", value: String(readCounterCv(mem, of.number)), about: "Stan licznika" },
          { name: "Q", type: "Bool", value: readCounterQ(mem, of.number) ? "TRUE" : "FALSE", about: "Wyjście licznika (QU albo QD)" },
        ];
  });

  const now = (tag: PlcSymbol) => valueText(readMemoryValue(plc.memory, { area: tag.area, index: tag.index }), tag.data_type);

  async function tell(result: Promise<string>) {
    const error = await result;
    if (error) plc.message = error;
  }

  function setStart(tag: PlcSymbol, text: string): string {
    const value = parseValue(text, tag.data_type);
    if (value === null) {
      return tag.data_type === "bool" ? "TRUE albo FALSE" : tag.data_type === "int" ? "Od -32768 do 32767" : "Od 0 do 65535, także 16#FF";
    }
    siemens.setStart(tag, value);
    return "";
  }

  async function remove(tag: PlcSymbol) {
    const uses = siemens.uses([tag]);
    if (uses.length) {
      const agreed = await dialogs.confirm({
        title: `Usunąć ${memberName(tag)}?`,
        text: `Zmiennej używają: ${uses.slice(0, 5).join("; ")}. Zostanie tam adres bez nazwy.`,
        confirmLabel: "Usuń",
        danger: true,
      });
      if (!agreed) return;
    }
    await tell(siemens.removeTags([tag]));
  }
</script>

<div class="lad-paper">
  {#if !block}
    <p class="empty">Tego bloku danych już nie ma. Wybierz inny w drzewie projektu.</p>
  {:else}
    <div class="tia-page-header">
      <div>
        <h1>{block.name} <span class="number">[DB{block.number}]</span></h1>
        <p>
          {#if block.instance}
            Pamięć {block.instance.timer ? "timera (IEC_TIMER)" : "licznika (IEC_COUNTER)"}. Powstała razem z blokiem w programie
            i znika razem z nim.
          {:else if standard}
            Dostęp standardowy: zmienne mają stałe adresy %DB1.DBW. Retain obejmuje cały blok.
          {:else}
            Dostęp zoptymalizowany: zmienne mają nazwy, a nie adresy. W programie wpisz np. {block.name}.{tags[0] ? memberName(tags[0]) : "Zmienna"}.
          {/if}
        </p>
      </div>
      {#if !block.instance}
        <div class="tia-actions">
          {#if !standard}
            <button type="button" class="tia-btn" onclick={() => (changing = true)}><Icon name="edit" size={13} /> Nazwa, numer, grupa</button>
          {/if}
          <button
            type="button"
            class="tia-btn"
            disabled={!tags.length}
            title="Wartości początkowe stają się aktualnymi, jak po wgraniu bloku"
            onclick={() => siemens.initialize(block.name)}><Icon name="refresh" size={13} /> Wpisz wartości początkowe</button
          >
          <button type="button" class="tia-btn tia-btn-primary" onclick={() => tell(siemens.addMember(block.name))}
            ><Icon name="plus" size={13} /> Dodaj zmienną</button
          >
        </div>
      {/if}
    </div>

    <div class="tia-table-wrap">
      {#if block.instance}
        <table class="tia-table">
          <thead><tr><th>Name</th><th>Data type</th><th>Monitor value</th><th>Comment</th></tr></thead>
          <tbody>
            {#each memory as m (m.name)}
              <tr><td><strong>{m.name}</strong></td><td>{m.type}</td><td><code>{m.value}</code></td><td>{m.about}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <table class="tia-table wide">
          <thead>
            <tr>
              <th style="min-width:150px">Name</th>
              <th style="min-width:80px">Data type</th>
              {#if standard}<th>Offset</th>{/if}
              <th style="min-width:90px">Start value</th>
              <th>Monitor value</th>
              <th class="tick" title="Zachowuje wartość po zaniku zasilania">Retain</th>
              <th class="tick">Accessible from HMI/OPC UA/Web API</th>
              <th class="tick">Writable from HMI/OPC UA/Web API</th>
              <th class="tick">Visible in HMI engineering</th>
              <th class="tick" title="Nastawa: wartość można porównać i przepisać między projektem a sterownikiem">Setpoint</th>
              <th style="min-width:200px">Comment</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each tags as tag (tag.id)}
              {@const access = accessOf(tag)}
              <tr>
                <td><ValueCell value={memberName(tag)} label="Nazwa" accept={(t) => siemens.renameMember(block.name, tag, t)} /></td>
                <td>
                  <select
                    value={tag.data_type}
                    aria-label={`${memberName(tag)}: typ`}
                    onchange={async (e) => {
                      const select = e.currentTarget;
                      await tell(siemens.retype(block.name, tag, select.value as DataType));
                      select.value = plc.symbols.find((s) => s.id === tag.id)?.data_type ?? tag.data_type;
                    }}
                  >
                    {#each types as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
                  </select>
                </td>
                {#if standard}<td><code>{offsetText(tag)}</code></td>{/if}
                <td><ValueCell mono value={valueText(siemens.startOf(tag), tag.data_type)} label={`${memberName(tag)}: wartość początkowa`} accept={(t) => setStart(tag, t)} /></td>
                <td><code class:live={running}>{now(tag)}</code></td>
                <td class="tick">
                  <input type="checkbox" checked={access.retain} aria-label={`${memberName(tag)}: Retain`} onchange={(e) => tell(siemens.setAccess(tag, { retain: e.currentTarget.checked }))} />
                </td>
                <AccessCells {tag} />
                <td class="tick">
                  <input type="checkbox" checked={access.setpoint} aria-label={`${memberName(tag)}: Setpoint`} onchange={(e) => tell(siemens.setAccess(tag, { setpoint: e.currentTarget.checked }))} />
                </td>
                <td><ValueCell value={tag.comment} label={`${memberName(tag)}: komentarz`} accept={(t) => siemens.change(tag, { comment: t })} /></td>
                <td><button type="button" class="tia-btn" aria-label={`Usuń ${memberName(tag)}`} title="Usuń zmienną" onclick={() => remove(tag)}>×</button></td>
              </tr>
            {/each}
            {#each foreign as f (f.name)}
              <tr class="foreign" title="Tego typu symulator nie ma. Zmienna wraca do TIA Portal bez zmian.">
                <td>{f.name}</td>
                <td colspan={standard ? 11 : 10}>{f.type} — tylko w TIA Portal, wróci tam bez zmian</td>
              </tr>
            {/each}
            {#if !tags.length && !foreign.length}
              <tr><td colspan="12" class="empty">Blok jest pusty. Kliknij „Dodaj zmienną”.</td></tr>
            {/if}
          </tbody>
        </table>
      {/if}
    </div>
    {#if !block.instance}
      <p class="note">
        Retain, dostęp i Setpoint trafiają do TIA Portal i działają w sterowniku. Symulator ich nie odtwarza: pamięta wszystkie wartości do
        wyczyszczenia pamięci.
      </p>
    {/if}
  {/if}
</div>

{#if changing && block}<BlockDialog question={{ what: "change", key: block.key }} onClose={() => (changing = false)} />{/if}

<style>
  .number {
    font-family: var(--font-mono);
    font-weight: 400;
    color: var(--text-muted);
  }
  .wide th {
    white-space: normal;
    vertical-align: bottom;
  }
  .tia-table :global(.tick) {
    text-align: center;
    width: 84px;
  }
  .live {
    color: var(--green-text);
    font-weight: 700;
  }
  .foreign {
    color: var(--text-muted);
    font-style: italic;
  }
  .empty,
  .note {
    margin: 0;
    padding: 12px;
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
