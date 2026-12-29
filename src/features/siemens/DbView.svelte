<script lang="ts">
  /** A data block with the columns of TIA Portal. Every change counts at once. */
  import Button from "../../shared/components/Button.svelte";
  import { formats } from "../../shared/stores/formats.svelte";
  import FormatText from "../../shared/components/FormatText.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import type { PlcSymbol, SiemensTag } from "../../shared/types";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { readCounterCv, readCounterQ, readMemoryValue, readTimerEt, readTimerQ } from "../../shared/ladder/memoryRead";
  import AccessCells from "./AccessCells.svelte";
  import BlockDialog from "./BlockDialog.svelte";
  import { accessOf, DATA_BLOCK, DB_SOURCE, offsetText, parseValue, TYPES, valueText, type Member } from "../../shared/project/siemensBlocks";
  import { DECLARED, hasStart, startOfType, typeOf } from "../../shared/ladder/dataTypes";
  import { siemens } from "./siemens.svelte";
  import ValueCell from "./ValueCell.svelte";

  const block = $derived(siemens.blocks.find((b) => b.kind === "DB" && b.name === siemens.openDb));
  const members = $derived(block ? siemens.members(block.name) : []);
  const standard = $derived(block?.name === DATA_BLOCK);
  const running = $derived(plc.status?.run_state === "run");
  /** The simulator has only registers in this block. */
  const calculated = $derived(TYPES.filter((t) => !standard || t.id !== "bool").map((t) => t.name));
  const lists = $derived([
    { title: t("Liczone w symulatorze"), types: calculated },
    ...DECLARED().map((g, i) => (standard && i === 0 ? { ...g, types: ["Bool", ...g.types] } : g)),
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
          { name: "ET", type: "Time", value: `T#${readTimerEt(mem, of.number)}ms`, about: t("Czas, który upłynął") },
          { name: "Q", type: "Bool", value: readTimerQ(mem, of.number) ? "TRUE" : "FALSE", about: t("Wyjście timera") },
        ]
      : [
          { name: "CV", type: "Int", value: String(readCounterCv(mem, of.number)), about: t("Stan licznika") },
          { name: "Q", type: "Bool", value: readCounterQ(mem, of.number) ? "TRUE" : "FALSE", about: t("Wyjście licznika (QU albo QD)") },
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
      return tag.data_type === "bool" ? t("TRUE albo FALSE") : tag.data_type === "int" ? t("Od -32768 do 32767") : t("Od 0 do 65535, także 16#FF");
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
        title: t("Typ zmiennej {0}", m.name),
        label: t("Typ danych"),
        value: typeName(m),
        placeholder: t("Array[0..9] of Real"),
        hint: t("Np. Array[0..9] of Real, String[20], WString[50] albo \"Moj_typ\" – typ PLC z projektu w TIA Portal, w cudzysłowie."),
        confirmLabel: t("Ustaw"),
        check: (text) => (typeOf(text) ? null : t("Nie ma takiego typu. Przykład: Array[0..9] of Real")),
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
        title: t("Usunąć {0}?", m.name),
        text: t("Zmiennej używają: {0}. Zostanie tam adres bez nazwy.", uses.slice(0, 5).join("; ")),
        confirmLabel: t("Usuń"),
        danger: true,
      });
      if (!agreed) return;
    }
    await tell(siemens.removeMember(block!.name, m));
  }
</script>

<div class="lad-paper">
  {#if !block}
    <p class="empty">{t("Tego bloku danych już nie ma. Wybierz inny w drzewie projektu.")}</p>
  {:else}
    <div class="tia-page-header">
      <div>
        <h1>{block.name} <span class="number">{t("[DB{0}]", block.number)}</span></h1>
        <p>
          {#if block.instance}
            {t("Pamięć {0}. Powstała razem z blokiem w programie i znika razem z nim.", block.instance.timer ? t("timera (IEC_TIMER)") : t("licznika (IEC_COUNTER)"))}
          {:else if standard}
            {t("Dostęp standardowy: zmienne mają stałe adresy %DB1.DBW. Retain obejmuje cały blok.")}
          {:else}
            {t("Dostęp zoptymalizowany: zmienne mają nazwy, a nie adresy. W programie wpisz np. {0}.{1}.", block.name, members.find((m) => m.tag)?.name ?? t("Zmienna"))}
          {/if}
        </p>
      </div>
      {#if !block.instance}
        <div class="tia-actions">
          {#if !standard}
            <Button onclick={() => (changing = true)}><Icon name="edit" size={16} /> {t("Nazwa, numer, grupa")}</Button>
          {/if}
          <Button
            disabled={!members.some((m) => m.tag)}
            title={t("Wartości początkowe stają się aktualnymi, jak po wgraniu bloku")}
            onclick={() => siemens.initialize(block.name)}><Icon name="refresh" size={16} /> {t("Wpisz wartości początkowe")}</Button
          >
          <Button kind="primary" onclick={() => tell(siemens.addMember(block.name))}
            ><Icon name="plus" size={16} /> {t("Dodaj zmienną")}</Button
          >
        </div>
      {/if}
    </div>

    <div class="tia-table-wrap">
      {#if block.instance}
        <table class="tia-table">
          <thead><tr><th>{t("Name")}</th><th>{t("Data type")}</th><th>{t("Monitor value")}</th><th>{t("Comment")}</th></tr></thead>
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
              <th style="min-width:150px">{t("Name")}</th>
              <th style="min-width:80px">{t("Data type")}</th>
              {#if standard}<th>{t("Offset")}</th>{/if}
              <th style="min-width:90px">{t("Start value")}</th>
              <th>{t("Monitor value")}</th>
              <th class="tick" title={t("Zachowuje wartość po zaniku zasilania")}>{t("Retain")}</th>
              <th class="tick">{t("Accessible from HMI/OPC UA/Web API")}</th>
              <th class="tick">{t("Writable from HMI/OPC UA/Web API")}</th>
              <th class="tick">{t("Visible in HMI engineering")}</th>
              <th class="tick" title={t("Nastawa: wartość można porównać i przepisać między projektem a sterownikiem")}>{t("Setpoint")}</th>
              <th style="min-width:200px">{t("Comment")}</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each members as m (m.tag?.id ?? `var:${m.name}`)}
              {@const access = accessOf(m.tag ?? m.declared)}
              {@const type = typeName(m)}
              {@const set = (change: Partial<SiemensTag>) => tell(siemens.setMemberAccess(block.name, m, change))}
              <tr>
                <td><ValueCell value={m.name} label={t("Nazwa")} accept={(t) => siemens.rename(block.name, m, t)} /></td>
                <td>
                  <select class="type" value={type} title={type} aria-label={t("{0}: typ", m.name)} onchange={(e) => chooseType(m, e.currentTarget)}>
                    {#if !lists.some((l) => l.types.includes(type))}<option value={type}>{type}</option>{/if}
                    {#each lists as list (list.title)}
                      <optgroup label={list.title}>
                        {#each list.types as t (t)}<option value={t}>{t}</option>{/each}
                      </optgroup>
                    {/each}
                    <optgroup label={t("Złożone")}>
                      <option value={OTHER}>{t("Array, String[n], typ PLC…")}</option>
                    </optgroup>
                  </select>
                </td>
                {#if standard}<td><code title={m.tag ? undefined : t("Offset nada TIA Portal")}>{m.tag ? offsetText(m.tag) : "…"}</code></td>{/if}
                <td>
                  {#if m.tag}
                    <ValueCell mono value={valueText(siemens.startOf(m.tag), m.tag.data_type)} label={t("{0}: wartość początkowa", m.name)} accept={(t) => setStart(m.tag, t)} />
                  {:else if hasStart(type)}
                    <ValueCell
                      mono
                      value={m.declared.start ?? ""}
                      placeholder={t("domyślna")}
                      label={t("{0}: wartość początkowa", m.name)}
                      accept={(t) => setDeclaredStart(m, type, t)}
                    />
                  {:else}
                    <span class="muted" title={t("Wartości elementów ustaw w TIA Portal; zostaną tam przy następnym transferze")}>{t("w TIA Portal")}</span>
                  {/if}
                </td>
                <td>
                  {#if m.tag}<code class:live={running}><FormatText name={formats.place(m.tag)} label={m.tag.name} type={m.tag.data_type} value={now(m.tag)} /></code>
                  {:else}<span class="muted" title={t("Symulator nie liczy typu {0}", type)}>—</span>{/if}
                </td>
                <td class="tick">
                  <input type="checkbox" checked={access.retain} aria-label={t("{0}: Retain", m.name)} onchange={(e) => set({ retain: e.currentTarget.checked })} />
                </td>
                <AccessCells name={m.name} of={m.tag ?? m.declared} {set} />
                <td class="tick">
                  <input type="checkbox" checked={access.setpoint} aria-label={t("{0}: Setpoint", m.name)} onchange={(e) => set({ setpoint: e.currentTarget.checked })} />
                </td>
                <td>
                  <ValueCell
                    value={(m.tag ?? m.declared).comment ?? ""}
                    label={t("{0}: komentarz", m.name)}
                    accept={(t) => {
                      if (m.tag) return siemens.change(m.tag, { comment: t });
                      siemens.setDeclared(block.name, m, { comment: t });
                      return "";
                    }}
                  />
                </td>
                <td><Button aria-label={t("Usuń {0}", m.name)} title={t("Usuń zmienną")} onclick={() => remove(m)}>×</Button></td>
              </tr>
            {/each}
            {#each foreign as f (f.name)}
              <tr class="foreign" title={t("Tej zmiennej nie można tu edytować. Wraca do TIA Portal bez zmian.")}>
                <td>{f.name}</td>
                <td colspan={standard ? 11 : 10}>{t("{0} — tylko w TIA Portal, wróci tam bez zmian", f.type)}</td>
              </tr>
            {/each}
            {#if !members.length && !foreign.length}
              <tr><td colspan="12" class="empty">{t("Blok jest pusty. Kliknij „Dodaj zmienną”.")}</td></tr>
            {/if}
          </tbody>
        </table>
      {/if}
    </div>
    {#if !block.instance}
      <p class="note">
        {#if members.some((m) => m.declared)}
          {t("Zmienne ze znakiem „—” w Monitor value mają typ, którego symulator nie liczy: trafiają do TIA Portal, ale tutaj nie użyjesz ich w programie.")}
        {/if}
        {t("Retain, dostęp i Setpoint trafiają do TIA Portal i działają w sterowniku. Symulator ich nie odtwarza: pamięta wszystkie wartości do wyczyszczenia pamięci.")}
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
    font-weight: 600;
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
