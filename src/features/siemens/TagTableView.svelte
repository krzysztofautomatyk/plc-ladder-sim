<script lang="ts">
  /** PLC tags with the columns of TIA Portal. Every change counts at once. */
  import Button from "../../shared/components/Button.svelte";
  import { formats } from "../../shared/stores/formats.svelte";
  import FormatText from "../../shared/components/FormatText.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { uid } from "../../shared/samples/demoProgram";
  import type { DataType, PlcSymbol } from "../../shared/types";
  import { plc } from "../../shared/stores/plc.svelte";
  import { addressError } from "../../shared/ladder/elementFields";
  import { freeIndex, takenIndexes } from "../../shared/ladder/address/freeAddress";
  import { readMemoryValue } from "../../shared/ladder/memoryRead";
  import { numberText, parseDouble, readNumber } from "../../shared/ladder/numberTypes";
  import { parseSiemens } from "../../shared/ladder/address/siemensAddress";
  import AccessCells from "./AccessCells.svelte";
  import { DEFAULT_TABLE, doubleOf, freeName, isPlcTag, nameError, placeText, TAG_TYPES, valueText, withAccess } from "../../shared/project/siemensBlocks";
  import { siemens } from "./siemens.svelte";
  import ValueCell from "./ValueCell.svelte";

  const table = $derived(siemens.openTable);
  const tags = $derived(plc.symbols.filter((t) => isPlcTag(t) && (table === null || (t.siemens?.table ?? "") === table)));
  const running = $derived(plc.status?.run_state === "run");
  const isBit = (tag: PlcSymbol) => ["discrete", "coil", "memory_bit"].includes(tag.area);

  async function tell(result: Promise<string>) {
    const error = await result;
    if (error) plc.problem = error;
  }

  function add() {
    const index = freeIndex("discrete", takenIndexes(plc.programs, plc.symbols), plc.memoryConfig) ?? 0;
    const tag: PlcSymbol = {
      id: uid("tag"),
      name: freeName("Tag", siemens.otherNames()),
      area: "discrete",
      index,
      data_type: "bool",
      comment: "",
      address_display: "",
    };
    void tell(siemens.addTag(table ? withAccess(tag, { table }) : tag));
  }

  function rename(tag: PlcSymbol, text: string) {
    const others = siemens.otherNames().filter((n) => n !== tag.name);
    return nameError(text, others) || siemens.change(tag, { name: text.trim() });
  }

  function liveText(tag: PlcSymbol): string {
    const a = { area: tag.area, index: tag.index };
    const double = doubleOf(tag.data_type);
    return double ? numberText(double, readNumber(plc.memory, a, double)) : valueText(readMemoryValue(plc.memory, a), tag.data_type);
  }

  function move(tag: PlcSymbol, text: string) {
    // %MD20 is a number of 32 bits, %MW20 one of 16.
    const double = parseDouble(text);
    const a = double ?? parseSiemens(text);
    if (!a || a.area === "holding") return t("Przykłady: %I0.0, %Q0.1, %M10.2, %MW20, %IW64, %QW64, %MD24");
    if (a.bit != null) return t("Tag dostaje całe słowo, nie jego bit.");
    const bit = ["discrete", "coil", "memory_bit"].includes(a.area);
    const error = addressError(a, bit ? "bit" : "word", plc.memoryConfig) || (double ? addressError({ ...a, index: a.index + 1 }, "word", plc.memoryConfig) : null);
    if (error) return error;
    const other = plc.symbols.find((t) => t.id !== tag.id && isPlcTag(t) && t.area === a.area && t.index === a.index);
    if (other) return t("Ten adres ma już tag {0}.", other.name);
    const kept = tag.data_type !== "bool" && !!double === !!doubleOf(tag.data_type) ? tag.data_type : null;
    const data_type: DataType = bit ? "bool" : (kept ?? (double ? "d_int" : "int"));
    return siemens.change(tag, { area: a.area, index: a.index, data_type });
  }
</script>

<div class="lad-paper">
  <div class="tia-page-header">
    <div>
      <h1>{table === null ? t("PLC tags") : table || DEFAULT_TABLE()} <span class="count">[{tags.length}]</span></h1>
      <p>{t("Wejścia, wyjścia i markery. Zmienne z wartością początkową dodaj w bloku danych (DB).")}</p>
    </div>
    <div class="tia-actions">
      <Button kind="primary" onclick={add}><Icon name="plus" size={16} /> {t("Dodaj tag")}</Button>
    </div>
  </div>
  <div class="tia-table-wrap">
    <table class="tia-table wide">
      <thead>
        <tr>
          <th style:min-width="150px">{t("Name")}</th>
          {#if table === null}<th>{t("Tag table")}</th>{/if}
          <th style:min-width="80px">{t("Data type")}</th>
          <th style:min-width="100px">{t("Address")}</th>
          <th>{t("Monitor value")}</th>
          <th class="tick">{t("Accessible from HMI/OPC UA/Web API")}</th>
          <th class="tick">{t("Writable from HMI/OPC UA/Web API")}</th>
          <th class="tick">{t("Visible in HMI engineering")}</th>
          <th style:min-width="200px">{t("Comment")}</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each tags as tag (tag.id)}
          <tr>
            <td><ValueCell value={tag.name} label={t("Nazwa tagu")} accept={(t) => rename(tag, t)} /></td>
            {#if table === null}
              <td>
                <select value={tag.siemens?.table ?? ""} aria-label={t("{0}: tabela", tag.name)} onchange={(e) => tell(siemens.setAccess(tag, { table: e.currentTarget.value }))}>
                  <option value="">{DEFAULT_TABLE()}</option>
                  {#each siemens.tables as t (t)}<option value={t}>{t}</option>{/each}
                </select>
              </td>
            {/if}
            <td>
              {#if isBit(tag)}
                {t("Bool")}
              {:else}
                <select value={tag.data_type} aria-label={t("{0}: typ", tag.name)} onchange={(e) => tell(siemens.change(tag, { data_type: e.currentTarget.value as DataType }))}>
                  {#each TAG_TYPES.filter((t) => t.id !== "bool") as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
                </select>
              {/if}
            </td>
            <td><ValueCell mono value={placeText(tag)} label={t("{0}: adres", tag.name)} accept={(t) => move(tag, t)} /></td>
            <td><code class:live={running}><FormatText name={formats.place(tag)} label={tag.name} type={tag.data_type} value={liveText(tag)} /></code></td>
            <AccessCells
                  name={tag.name}
                  of={tag}
                  set={async (change) => {
                    const error = await siemens.setAccess(tag, change);
                    if (error) plc.problem = error;
                  }}
                />
            <td><ValueCell value={tag.comment} label={t("{0}: komentarz", tag.name)} accept={(t) => siemens.change(tag, { comment: t })} /></td>
            <td><Button aria-label={t("Usuń {0}", tag.name)} title={t("Usuń tag")} onclick={() => tell(siemens.removeTags([tag]))}>×</Button></td>
          </tr>
        {:else}
          <tr><td colspan="10" class="empty">{t("Ta tabela nie ma jeszcze tagów. Kliknij „Dodaj tag”.")}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .count {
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
    width: 90px;
  }
  .live {
    color: var(--green-text);
    font-weight: 600;
  }
  .empty {
    padding: 12px;
    color: var(--text-muted);
  }
</style>
