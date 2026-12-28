<script lang="ts">
  /** A data block with the columns of TIA Portal. Every change counts at once. */
  import Icon from "../../shared/components/Icon.svelte";
  import type { PlcSymbol, SiemensTag } from "../../shared/lib/types";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { readCounterCv, readCounterQ, readMemoryValue, readTimerEt, readTimerQ } from "../ladder/lib/memoryRead";
  import AccessCells from "./AccessCells.svelte";
  import BlockDialog from "./BlockDialog.svelte";
  import { accessOf, DATA_BLOCK, DB_SOURCE, offsetText, parseValue, TYPES, valueText, type Member } from "./blocks";
  import { DECLARED, hasStart, startOfType, typeOf } from "./dataTypes";
  import { siemens } from "./siemens.svelte";
  import ValueCell from "./ValueCell.svelte";

  const block = $derived(siemens.blocks.find((b) => b.kind === "DB" && b.name === siemens.openDb));
  const members = $derived(block ? siemens.members(block.name) : []);
  const standard = $derived(block?.name === DATA_BLOCK);
  const running = $derived(plc.status?.run_state === "run");
  /** The simulator has only registers in this block. */
  const calculated = $derived(TYPES.filter((t) => !standard || t.id !== "bool").map((t) => t.name));
  const lists = $derived([
    { title: "Liczone w symulatorze", types: calculated },
    ...DECLARED.map((g, i) => (standard && i === 0 ? { ...g, types: ["Bool", ...g.types] } : g)),
  ]);
  const OTHER = "?";
  let changing = $state(false);

  /** Members from TIA Portal that cannot be listed, for example with a dot in the name. */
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

  const typeName = (m: Member) => (m.tag ? (TYPES.find((t) => t.id === m.tag.data_type)?.name ?? m.tag.data_type) : m.declared.type);

  async function chooseType(m: Member, select: HTMLSelectElement) {
    let type: string | null = select.value;
    // The list shows the old type until the new one is taken.
    select.value = typeName(m);
    if (type === OTHER) {
      const typed = await dialogs.prompt({
        title: `Typ zmiennej ${m.name}`,
        label: "Typ danych",
        value: typeName(m),
        placeholder: "Array[0..9] of Real",
        hint: 'Np. Array[0..9] of Real, String[20], WString[50] albo "Moj_typ" – typ PLC z projektu w TIA Portal, w cudzysłowie.',
        confirmLabel: "Ustaw",
        check: (text) => (typeOf(text) ? null : "Nie ma takiego typu. Przykład: Array[0..9] of Real"),
      });
      type = typed && typeOf(typed);
    }
    if (!type || !block || type === typeName(m)) return;
    await tell(siemens.setType(block.name, m, type));
  }

  function setDeclaredStart(m: Member, type: string, text: string): string {
    const result = startOfType(text, type);
    if ("error" in result) return result.error;
    siemens.setDeclared(block!.name, m, { start: result.value });
    return "";
  }

  async function remove(m: Member) {
    const uses = m.tag ? siemens.uses([m.tag]) : [];
    if (uses.length) {
      const agreed = await dialogs.confirm({
        title: `Usunąć ${m.name}?`,
        text: `Zmiennej używają: ${uses.slice(0, 5).join("; ")}. Zostanie tam adres bez nazwy.`,
        confirmLabel: "Usuń",
        danger: true,
      });
      if (!agreed) return;
    }
    await tell(siemens.removeMember(block!.name, m));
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
            Dostęp zoptymalizowany: zmienne mają nazwy, a nie adresy. W programie wpisz np. {block.name}.{members.find((m) => m.tag)?.name ?? "Zmienna"}.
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
            disabled={!members.some((m) => m.tag)}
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
            {#each members as m (m.tag?.id ?? `var:${m.name}`)}
              {@const access = accessOf(m.tag ?? m.declared)}
              {@const type = typeName(m)}
              {@const set = (change: Partial<SiemensTag>) => tell(siemens.setMemberAccess(block.name, m, change))}
              <tr>
                <td><ValueCell value={m.name} label="Nazwa" accept={(t) => siemens.rename(block.name, m, t)} /></td>
                <td>
                  <select class="type" value={type} title={type} aria-label={`${m.name}: typ`} onchange={(e) => chooseType(m, e.currentTarget)}>
                    {#if !lists.some((l) => l.types.includes(type))}<option value={type}>{type}</option>{/if}
                    {#each lists as list (list.title)}
                      <optgroup label={list.title}>
                        {#each list.types as t (t)}<option value={t}>{t}</option>{/each}
                      </optgroup>
                    {/each}
                    <optgroup label="Złożone">
                      <option value={OTHER}>Array, String[n], typ PLC…</option>
                    </optgroup>
                  </select>
                </td>
                {#if standard}<td><code title={m.tag ? undefined : "Offset nada TIA Portal"}>{m.tag ? offsetText(m.tag) : "…"}</code></td>{/if}
                <td>
                  {#if m.tag}
                    <ValueCell mono value={valueText(siemens.startOf(m.tag), m.tag.data_type)} label={`${m.name}: wartość początkowa`} accept={(t) => setStart(m.tag, t)} />
                  {:else if hasStart(type)}
                    <ValueCell
                      mono
                      value={m.declared.start ?? ""}
                      placeholder="domyślna"
                      label={`${m.name}: wartość początkowa`}
                      accept={(t) => setDeclaredStart(m, type, t)}
                    />
                  {:else}
                    <span class="muted" title="Wartości elementów ustaw w TIA Portal; zostaną tam przy następnym transferze">w TIA Portal</span>
                  {/if}
                </td>
                <td>
                  {#if m.tag}<code class:live={running}>{now(m.tag)}</code>
                  {:else}<span class="muted" title={`Symulator nie liczy typu ${type}`}>—</span>{/if}
                </td>
                <td class="tick">
                  <input type="checkbox" checked={access.retain} aria-label={`${m.name}: Retain`} onchange={(e) => set({ retain: e.currentTarget.checked })} />
                </td>
                <AccessCells name={m.name} of={m.tag ?? m.declared} {set} />
                <td class="tick">
                  <input type="checkbox" checked={access.setpoint} aria-label={`${m.name}: Setpoint`} onchange={(e) => set({ setpoint: e.currentTarget.checked })} />
                </td>
                <td>
                  <ValueCell
                    value={(m.tag ?? m.declared).comment ?? ""}
                    label={`${m.name}: komentarz`}
                    accept={(t) => {
                      if (m.tag) return siemens.change(m.tag, { comment: t });
                      siemens.setDeclared(block.name, m, { comment: t });
                      return "";
                    }}
                  />
                </td>
                <td><button type="button" class="tia-btn" aria-label={`Usuń ${m.name}`} title="Usuń zmienną" onclick={() => remove(m)}>×</button></td>
              </tr>
            {/each}
            {#each foreign as f (f.name)}
              <tr class="foreign" title="Tej zmiennej nie można tu edytować. Wraca do TIA Portal bez zmian.">
                <td>{f.name}</td>
                <td colspan={standard ? 11 : 10}>{f.type} — tylko w TIA Portal, wróci tam bez zmian</td>
              </tr>
            {/each}
            {#if !members.length && !foreign.length}
              <tr><td colspan="12" class="empty">Blok jest pusty. Kliknij „Dodaj zmienną”.</td></tr>
            {/if}
          </tbody>
        </table>
      {/if}
    </div>
    {#if !block.instance}
      <p class="note">
        {#if members.some((m) => m.declared)}
          Zmienne ze znakiem „—” w Monitor value mają typ, którego symulator nie liczy: trafiają do TIA Portal, ale tutaj nie użyjesz
          ich w programie.
        {/if}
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
  .type {
    max-width: 190px;
  }
  .muted {
    color: var(--text-muted);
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
