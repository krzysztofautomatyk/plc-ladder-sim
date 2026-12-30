<script lang="ts">
  /**
   * Live SCADA register map of the active project. Water Tank keeps its
   * hand-written HR 100…150 table; every other project shows the saved map.
   */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { importOf } from "../../shared/project/imported";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { ModbusTable } from "../../shared/types";
  import {
    createWaterTankModbusMap,
    exportWaterTankRegisterMapJson,
    waterTankRegisterTable,
    type WaterTankRegisterRow,
  } from "../../shared/samples/waterTankModbusMap";
  import { copyToClipboard } from "../../shared/lib/copyToClipboard";
  import RegisterBits from "./RegisterBits.svelte";
  import RegisterConnection from "./RegisterConnection.svelte";
  import { reference } from "./registerTable";
  import {
    REGISTER_TABLE_LONG,
    buildProjectRegisterRows,
    exportProjectRegisterMapJson,
    modbusMapSignature,
    registerLiveValue,
    type RegisterLive,
  } from "./projectRegisterMap";

  type DisplayRow = Omit<WaterTankRegisterRow, "live"> & {
    live: RegisterLive;
    key?: string;
    table?: ModbusTable;
    tableLabel?: string;
    reference?: string;
    forceHolding?: number;
  };

  const WATER_TANK_ROWS = waterTankRegisterTable();
  const WATER_TANK_SIGNATURE = modbusMapSignature(createWaterTankModbusMap());

  const isWaterTank = $derived(modbusMapSignature(plc.modbusMap) === WATER_TANK_SIGNATURE);
  const projectRows = $derived(buildProjectRegisterRows(plc.modbusMap, plc.symbols));
  const rows = $derived<DisplayRow[]>(isWaterTank ? WATER_TANK_ROWS : projectRows);
  const projectTitle = $derived(plc.projectName || plc.program?.name || "Projekt");
  const projectSummary = $derived.by(() => {
    const list = projectRows;
    if (!list.length) return t("brak reguł w mapie Modbus");
    const tables = [...new Set(list.map((r) => r.table))].map((t) => REGISTER_TABLE_LONG()[t]);
    const min = Math.min(...list.map((r) => r.hr));
    const max = Math.max(...list.map((r) => r.hr));
    const allHolding = list.every((r) => r.table === "holding");
    const range = allHolding
      ? `HR ${min}${min === max ? "" : `…${max}`} (SCADA ${reference("holding", min)}${min === max ? "" : `…${reference("holding", max)}`})`
      : `${min}…${max}`;
    return t("{0} rejestrów · {1} · {2}", list.length, tables.join(", "), range);
  });

  let expandedKey = $state<string | null>("holding:100");
  let copySuccess = $state(false);

  function rowKey(row: DisplayRow): string {
    return row.key ?? `water:${row.hr}`;
  }

  async function handleCopyConfig() {
    const jsonStr = isWaterTank
      ? exportWaterTankRegisterMapJson(
          WATER_TANK_ROWS,
          (row) => liveValue(row),
          plc.modbus.port,
        )
      : exportProjectRegisterMapJson(
          projectRows,
          projectTitle,
          (row) => liveValue(row),
          plc.modbus.port,
        );
    const ok = await copyToClipboard(jsonStr);
    if (ok) {
      copySuccess = true;
      plc.message = t("Konfiguracja mapy rejestrów skopiowana do schowka jako JSON!");
      setTimeout(() => {
        copySuccess = false;
      }, 2500);
    } else {
      plc.problem = t("Nie udało się skopiować do schowka");
    }
  }

  function liveValue(row: DisplayRow): number | null {
    return registerLiveValue(row.live, plc.memory);
  }

  function hex16(n: number): string {
    return "0x" + (n & 0xffff).toString(16).toUpperCase().padStart(4, "0");
  }

  function toggleExpand(row: DisplayRow) {
    const key = rowKey(row);
    expandedKey = expandedKey === key ? null : key;
  }

  async function forceRow(row: DisplayRow) {
    if (row.access !== "R/W") return;
    const holding = row.live.kind === "holding" ? row.live.plcR : row.forceHolding;
    if (holding == null) return;
    const typed = await dialogs.prompt({
      title: t("Zmień wartość {0}", row.plc),
      subtitle: t("{0} · HR{1}", row.symbol, row.hr),
      label: t("Nowa wartość"),
      value: String(liveValue(row) ?? 0),
      confirmLabel: t("Zastosuj"),
      number: { min: 0, max: 65535 },
      slider: true,
    });
    if (typed === null) return;
    const v = Number(typed);
    // Prefer in-app force (bypasses Modbus write gate)
    await plc.setHolding(holding, v);
    plc.message = t("Wymuszono {0} / HR{1} = {2}", row.plc, row.hr, v);
  }
</script>

<div class="page">
  <header class="hdr">
    <div>
      <h1>{t("Mapa rejestrów Modbus — {0}", isWaterTank ? t("Water Tank") : projectTitle)}</h1>
      {#if isWaterTank}
        <p>
          {t("Po zastosowaniu tej mapy wszystkie sygnały stacji są w")} <strong>{t("HR 100…121")}</strong> {t("(FC03 czyta, FC06/16 zapisuje tylko R/W), a HR 122…150 to rezerwa i zwraca 0x02. Slave:")}
          <code>127.0.0.1:{plc.modbus.port}</code>.
          <strong>{t("HR109 = SP_P1_ON")}</strong> {t("(PLC R106, domyślnie 700) — nie mylić z PLC R109 (stała 0).")}
        </p>
      {:else}
        <p>
          {t("Projekt")} <strong>{projectTitle}</strong> {t("— {0}. Slave:", projectSummary)}
          <code>127.0.0.1:{plc.modbus.port}</code>{t(". Zapis R/W wymaga włączonego")}
          <strong>{t("Allow SCADA writes")}</strong>{t("; reguły R odrzucają zapis (0x02).")}
        </p>
      {/if}
    </div>
    <div class="actions">
      <Button
        class={[{ copied: copySuccess }]}
        title={t("Kopiuj pełną konfigurację mapy rejestrów wraz z opisami i typami danych do JSON")}
        onclick={handleCopyConfig}
      >
        {#if !copySuccess}<Icon name="copy" />{/if} {copySuccess ? t("✓ Skopiowano JSON!") : t("Kopiuj konfigurację (JSON)")}
      </Button>
      {#if isWaterTank}
        <Button kind="primary" onclick={() => plc.applyWaterTankMap()}>
          {t("Zastosuj mapę + włącz zapis")}
        </Button>
      {/if}
      <Button onclick={() => plc.setView("modbus")}>
        {t("Edytor reguł")}
      </Button>
      <Button onclick={() => plc.setView("ladder")}>
        {t("← LAD")}
      </Button>
    </div>
  </header>
  {#if importOf(plc.mainProgram)}<p class="of-s7">{t("W projekcie S7 widać tu osobną pamięć Watch i Modbus, a nie zmienne programu S7. Te są w Symulacja → Wartości i zdarzenia.")}</p>{/if}

  <RegisterConnection />

  <div class="legend">
    <span><i class="sw rw"></i> {t("R/W — FC06 OK gdy Allow writes")}</span>
    <span><i class="sw ro"></i> {t("R — write-protect (0x02)")}</span>
    <span><span class="badge">—</span> {t("rezerwa: odczyt i zapis zwracają 0x02")}</span>
    <span>{t("Klik live R/W → force z UI (bez Modbus)")}</span>
    {#if isWaterTank}
      <span>{t("HR109 = SP_P1_ON (R106) · HR108 = SP_STOP (R105) · HR110 = SP_P2_ON (R107)")}</span>
    {:else}
      <span>{t("Bit→Register: 1 rejestr = 16 bitów (b0 = najniższy adres PLC)")}</span>
    {/if}
  </div>

  <div class="table-wrap">
    <table class="reg-table">
      <thead>
        <tr>
          <th>{t("HR")}</th>
          <th>{t("Symbol")}</th>
          <th>{t("PLC")}</th>
          <th>R/W</th>
          <th>{t("Live")}</th>
          <th>{t("Hex")}</th>
          <th>{t("Opis")}</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row (rowKey(row))}
          {@const val = liveValue(row)}
          <tr
            class:pack={!!row.bits}
            class:reserved={row.live.kind === "reserved"}
            class:open={expandedKey === rowKey(row)}
          >
            <td
              class="hr"
              title={row.reference ? t("{0} · SCADA {1}", row.tableLabel ?? t("4x Holding"), row.reference) : undefined}
            >
              {#if row.bits}
                <button type="button" class="exp" onclick={() => toggleExpand(row)}>
                  {expandedKey === rowKey(row) ? "▼" : "▶"} {row.hr}
                </button>
              {:else}
                {row.hr}
              {/if}
            </td>
            <td class="sym" title={row.symbol}>{row.symbol}</td>
            <td class="plc" title={row.plc}>{row.plc}</td>
            <td>
              <span class="badge" class:rw={row.access === "R/W"}>{row.access}</span>
            </td>
            <td class="live">
              {#if val == null}
                —
              {:else if row.access === "R/W" && row.live.kind === "holding"}
                <button
                  type="button"
                  class="live-btn"
                  title={t("Force value (in-app)")}
                  onclick={() => forceRow(row)}
                >
                  <strong>{val}</strong>
                </button>
              {:else}
                <strong>{val}</strong>
              {/if}
            </td>
            <td class="hex mono">{val == null ? "—" : hex16(val)}</td>
            <td class="desc">{row.description}</td>
          </tr>
          {#if row.bits && expandedKey === rowKey(row)}
            <tr class="bit-row">
              <td colspan="7">
                <RegisterBits bits={row.bits} {val} />
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .of-s7 {
    margin: 0 0 12px;
    padding: 8px 12px;
    border-left: 4px solid var(--accent);
    background: var(--bg-card);
    color: var(--text-muted);
  }
  .page {
    height: 100%;
    overflow: auto;
    padding: 12px 16px 32px;
    background: var(--bg-card);
  }
  .hdr {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    justify-content: space-between;
    align-items: flex-start;
    margin-bottom: 10px;
  }
  h1 {
    margin: 0 0 4px;
    font-size: 20px;
    font-weight: 400;
    color: var(--text-strong);
  }
  .hdr p {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
    max-width: 640px;
    line-height: 1.4;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 12px;
    color: var(--text-muted);
    margin-bottom: 10px;
    align-items: center;
  }
  .live-btn {
    border: 1px solid var(--border);
    background: var(--accent-soft);
    padding: 1px 8px;
    cursor: pointer;
    font-variant-numeric: tabular-nums;
  }
  .live-btn:hover {
    border-color: var(--cds-border-interactive);
  }
  .live {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .sw {
    display: inline-block;
    width: 10px;
    height: 10px;
    margin-right: 4px;
    vertical-align: middle;
  }
  .sw.rw {
    background: var(--accent);
  }
  .sw.ro {
    background: var(--border-strong);
  }
  .table-wrap {
    background: var(--bg-card);
    border: 1px solid var(--border);
    overflow: clip;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }
  /* Fixed columns: live values change without moving the layout. */
  .reg-table {
    min-width: 880px;
    table-layout: fixed;
  }
  .reg-table th:nth-child(1) {
    width: 88px;
  }
  .reg-table th:nth-child(2) {
    width: 180px;
  }
  .reg-table th:nth-child(3) {
    width: 125px;
  }
  .reg-table th:nth-child(4) {
    width: 56px;
  }
  .reg-table th:nth-child(5) {
    width: 96px;
  }
  .reg-table th:nth-child(6) {
    width: 86px;
  }
  .reg-table th:nth-child(7) {
    width: auto;
  }
  .reg-table td {
    overflow-wrap: anywhere;
  }
  th {
    text-align: left;
    background: var(--cds-layer-accent-01);
    padding: 7px 8px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-strong);
    position: sticky;
    top: 0;
    z-index: 1;
  }
  td {
    padding: 5px 8px;
    border-bottom: 1px solid var(--border-subtle);
    vertical-align: top;
  }
  tr:hover td {
    background: var(--bg-card-2);
  }
  tr.reserved td {
    color: var(--text-faint);
    font-style: italic;
  }
  tr.pack td {
    background: var(--bg-card-2);
  }
  .hr {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--accent-text);
    white-space: nowrap;
  }
  .exp {
    border: none;
    background: transparent;
    font: inherit;
    font-weight: 600;
    color: var(--accent-text);
    cursor: pointer;
    padding: 0;
  }
  .sym {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--purple);
  }
  .plc {
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .live strong {
    display: inline-block;
    min-width: 4ch;
    text-align: right;
    font-family: var(--font-mono);
    font-size: 14px;
    color: var(--green-text);
    font-variant-numeric: tabular-nums;
  }
  .hex {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .mono {
    font-family: var(--font-mono);
  }
  .desc {
    color: var(--text);
    line-height: 1.3;
  }
  .badge {
    display: inline-block;
    font-size: 12px;
    font-weight: 600;
    padding: 1px 6px;
    background: var(--bg-card-2);
    color: var(--text-muted);
  }
  .badge.rw {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .bit-row td {
    background: var(--bg-card-2) !important;
    padding: 8px 12px 12px;
  }
</style>
