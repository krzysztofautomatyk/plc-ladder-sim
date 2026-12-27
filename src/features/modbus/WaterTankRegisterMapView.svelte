<script lang="ts">
  /**
   * Live SCADA register map of the active project. Water Tank keeps its
   * hand-written HR 100…150 table; every other project shows the saved map.
   */
  import { wordError } from "../../shared/components/PromptDialog.svelte";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { ModbusTable } from "../../shared/lib/types";
  import {
    createWaterTankModbusMap,
    exportWaterTankRegisterMapJson,
    waterTankRegisterTable,
    type WaterTankRegisterRow,
  } from "../../shared/lib/waterTankModbusMap";
  import { copyToClipboard } from "../../shared/lib/copyToClipboard";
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
    if (!list.length) return "brak reguł w mapie Modbus";
    const tables = [...new Set(list.map((r) => r.table))].map((t) => REGISTER_TABLE_LONG[t]);
    const min = Math.min(...list.map((r) => r.hr));
    const max = Math.max(...list.map((r) => r.hr));
    const allHolding = list.every((r) => r.table === "holding");
    const range = allHolding
      ? `HR ${min}${min === max ? "" : `…${max}`} (SCADA ${reference("holding", min)}${min === max ? "" : `…${reference("holding", max)}`})`
      : `${min}…${max}`;
    return `${list.length} rejestrów · ${tables.join(", ")} · ${range}`;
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
      plc.message = "Konfiguracja mapy rejestrów skopiowana do schowka jako JSON!";
      setTimeout(() => {
        copySuccess = false;
      }, 2500);
    } else {
      plc.message = "Nie udało się skopiować do schowka";
    }
  }

  function liveValue(row: DisplayRow): number | null {
    return registerLiveValue(row.live, plc.memory);
  }

  function hex16(n: number): string {
    return "0x" + (n & 0xffff).toString(16).toUpperCase().padStart(4, "0");
  }

  function bin16(n: number): string {
    return (n & 0xffff).toString(2).padStart(16, "0");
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
      title: `Zmień wartość ${row.plc}`,
      subtitle: `${row.symbol} · HR${row.hr}`,
      label: "Nowa wartość",
      value: String(liveValue(row) ?? 0),
      hint: "Liczba od 0 do 65535.",
      confirmLabel: "Zastosuj",
      check: wordError,
    });
    if (typed === null) return;
    const v = Number(typed);
    // Prefer in-app force (bypasses Modbus write gate)
    await plc.setHolding(holding, v);
    plc.message = `Wymuszono ${row.plc} / HR${row.hr} = ${v}`;
  }
</script>

<div class="page">
  <header class="hdr">
    <div>
      <h1>Mapa rejestrów Modbus — {isWaterTank ? "Water Tank" : projectTitle}</h1>
      {#if isWaterTank}
        <p>
          Po zastosowaniu tej mapy wszystkie sygnały stacji są w <strong>HR 100…121</strong> (FC03
          czyta, FC06/16 zapisuje tylko R/W), a HR 122…150 to rezerwa i zwraca 0x02. Slave:
          <code>127.0.0.1:{plc.modbus.port}</code>.
          <strong>HR109 = SP_P1_ON</strong> (PLC R106, domyślnie 700) — nie mylić z PLC R109 (stała 0).
        </p>
      {:else}
        <p>
          Projekt <strong>{projectTitle}</strong> — {projectSummary}. Slave:
          <code>127.0.0.1:{plc.modbus.port}</code>. Zapis R/W wymaga włączonego
          <strong>Allow SCADA writes</strong>; reguły R odrzucają zapis (0x02).
        </p>
      {/if}
    </div>
    <div class="actions">
      <button
        type="button"
        class="tia-btn"
        class:copied={copySuccess}
        title="Kopiuj pełną konfigurację mapy rejestrów wraz z opisami i typami danych do JSON"
        onclick={handleCopyConfig}
      >
        {copySuccess ? "✓ Skopiowano JSON!" : "📋 Kopiuj konfigurację (JSON)"}
      </button>
      {#if isWaterTank}
        <button type="button" class="tia-btn tia-btn-primary" onclick={() => plc.applyWaterTankMap()}>
          Zastosuj mapę + włącz zapis
        </button>
      {/if}
      <button type="button" class="tia-btn" onclick={() => plc.setView("modbus")}>
        Edytor reguł
      </button>
      <button type="button" class="tia-btn" onclick={() => plc.setView("ladder")}>
        ← LAD
      </button>
    </div>
  </header>

  <!-- Connection / write gate — ServerDeviceFailure 0x04 when writes OFF -->
  <div
    class="conn"
    class:ok={plc.modbus.running && plc.modbus.write_enabled}
    class:warn={plc.modbus.running && !plc.modbus.write_enabled}
    class:off={!plc.modbus.running}
  >
    <div class="conn-left">
      <span class="pill" class:on={plc.modbus.running}>
        MB {plc.modbus.running ? "ON" : "OFF"} :{plc.modbus.port}
      </span>
      <span class="pill" class:on={plc.modbus.write_enabled} class:bad={!plc.modbus.write_enabled}>
        SCADA write: {plc.modbus.write_enabled ? "ON" : "OFF"}
      </span>
      {#if !plc.modbus.write_enabled}
        <span class="hint-err">
          FC06/16 → exception <strong>0x04 ServerDeviceFailure</strong> dopóki zapis wyłączony
        </span>
      {/if}
    </div>
    <div class="conn-actions">
      {#if !plc.modbus.running}
        <button type="button" class="tia-btn tia-btn-primary" onclick={() => plc.startModbus()}
          >Start Modbus</button
        >
      {:else}
        <button type="button" class="tia-btn" onclick={() => plc.stopModbus()}>Stop Modbus</button>
      {/if}
      <label class="write-tog">
        <input
          type="checkbox"
          checked={plc.modbus.write_enabled}
          onchange={(e) => plc.setModbusWriteEnabled(e.currentTarget.checked)}
        />
        Allow SCADA writes
      </label>
    </div>
  </div>

  <div class="legend">
    <span><i class="sw rw"></i> R/W — FC06 OK gdy Allow writes</span>
    <span><i class="sw ro"></i> R — write-protect (0x02)</span>
    <span><span class="badge">—</span> rezerwa: odczyt i zapis zwracają 0x02</span>
    <span>Klik live R/W → force z UI (bez Modbus)</span>
    {#if isWaterTank}
      <span>HR109 = SP_P1_ON (R106) · HR108 = SP_STOP (R105) · HR110 = SP_P2_ON (R107)</span>
    {:else}
      <span>Bit→Register: 1 rejestr = 16 bitów (b0 = najniższy adres PLC)</span>
    {/if}
  </div>

  <div class="table-wrap">
    <table class="reg-table">
      <thead>
        <tr>
          <th>HR</th>
          <th>Symbol</th>
          <th>PLC</th>
          <th>R/W</th>
          <th>Live</th>
          <th>Hex</th>
          <th>Opis</th>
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
              title={row.reference ? `${row.tableLabel ?? "4x Holding"} · SCADA ${row.reference}` : undefined}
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
                  title="Force value (in-app)"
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
                <div class="bits">
                  <div class="bin mono">
                    bits15…0:
                    <strong>{val == null ? "—" : bin16(val)}</strong>
                  </div>
                  <table class="bit-table">
                    <thead>
                      <tr>
                        <th>Bit</th>
                        <th>Tag</th>
                        <th>Stan</th>
                        <th>Znaczenie</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each row.bits as b}
                        {@const on = val != null && ((val >> b.bit) & 1) === 1}
                        <tr class:on>
                          <td>{b.bit}</td>
                          <td class="mono">{b.tag}</td>
                          <td><span class="bit" class:on>{on ? "1" : "0"}</span></td>
                          <td>{b.meaning}</td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .page {
    height: 100%;
    overflow: auto;
    padding: 12px 16px 32px;
    background: var(--bg-card-2);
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
    font-size: 16px;
    color: var(--accent-text);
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
  .conn {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 10px;
    align-items: center;
    padding: 8px 12px;
    border-radius: 4px;
    border: 1px solid var(--border);
    margin-bottom: 10px;
    font-size: 12px;
  }
  .conn.ok {
    background: var(--green-soft);
    border-color: var(--green);
  }
  .conn.warn {
    background: var(--amber-soft);
    border-color: var(--amber);
  }
  .conn.off {
    background: var(--red-soft);
    border-color: var(--red);
  }
  .conn-left {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .conn-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .pill {
    font-family: Consolas, monospace;
    font-weight: 700;
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 3px;
    background: var(--bg-card-2);
    color: var(--text-muted);
  }
  .pill.on {
    background: var(--green);
    color: var(--accent-contrast);
  }
  .pill.bad {
    background: var(--red);
    color: var(--accent-contrast);
  }
  .hint-err {
    font-size: 11px;
    color: var(--red-text);
  }
  .write-tog {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    cursor: pointer;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 11px;
    color: var(--text-muted);
    margin-bottom: 10px;
    align-items: center;
  }
  .live-btn {
    border: 1px solid var(--border);
    background: var(--accent-soft);
    border-radius: 3px;
    padding: 1px 8px;
    cursor: pointer;
    font-variant-numeric: tabular-nums;
  }
  .live-btn:hover {
    border-color: #0078a8;
  }
  .live {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .sw {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: 2px;
    margin-right: 4px;
    vertical-align: middle;
  }
  .sw.rw {
    background: var(--accent);
  }
  .sw.ro {
    background: #9aa3ab;
  }
  .table-wrap {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 4px;
    overflow: auto;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.06);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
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
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--border);
    padding: 7px 8px;
    font-size: 11px;
    font-weight: 700;
    color: var(--accent-text);
    position: sticky;
    top: 0;
    z-index: 1;
  }
  td {
    padding: 5px 8px;
    border-bottom: 1px solid #e8ecf0;
    vertical-align: top;
  }
  tr:hover td {
    background: var(--bg-card-2);
  }
  tr.reserved td {
    color: #9aa3ab;
    font-style: italic;
  }
  tr.pack td {
    background: var(--bg-card-2);
  }
  .hr {
    font-family: Consolas, monospace;
    font-weight: 800;
    color: var(--accent-text);
    white-space: nowrap;
  }
  .exp {
    border: none;
    background: transparent;
    font: inherit;
    font-weight: 800;
    color: var(--accent-text);
    cursor: pointer;
    padding: 0;
  }
  .sym {
    font-family: Consolas, monospace;
    font-weight: 700;
    color: var(--purple);
  }
  .plc {
    font-family: Consolas, monospace;
    font-size: 11px;
  }
  .live strong {
    display: inline-block;
    min-width: 4ch;
    text-align: right;
    font-family: Consolas, monospace;
    font-size: 13px;
    color: var(--green-text);
    font-variant-numeric: tabular-nums;
  }
  .hex {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .mono {
    font-family: Consolas, monospace;
  }
  .desc {
    color: var(--text);
    line-height: 1.3;
  }
  .badge {
    display: inline-block;
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 2px;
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
  .bin {
    font-size: 11px;
    margin-bottom: 6px;
    color: var(--text);
  }
  .bit-table {
    width: auto;
    min-width: 420px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  .bit-table th {
    position: static;
    font-size: 10px;
    padding: 4px 8px;
  }
  .bit-table td {
    padding: 3px 8px;
    font-size: 11px;
    border-bottom: 1px solid #eef1f4;
  }
  .bit-table tr.on td {
    background: var(--green-soft);
  }
  .bit {
    display: inline-block;
    min-width: 18px;
    text-align: center;
    font-family: Consolas, monospace;
    font-weight: 800;
    border-radius: 2px;
    background: var(--bg-card-2);
    padding: 0 4px;
  }
  .bit.on {
    background: var(--green);
    color: var(--accent-contrast);
  }
</style>
