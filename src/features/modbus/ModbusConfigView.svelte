<script lang="ts">
  /**
   * Enterprise Modbus Translation Matrix — connection + rule editor.
   * Mapping types: Direct · Bit→Register · Register→Bit
   * Write protect: per-rule flag + global Strict / Silent Drop mode.
   */
  import { t } from "../../shared/i18n/index.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { MappingType, MemArea, ModbusMapEntry, ModbusTable } from "../../shared/types";
  import { uid } from "../../shared/samples/demoProgram";
  import { copyToClipboard } from "../../shared/lib/copyToClipboard";
  import { downloadText } from "../../shared/lib/downloadText";
  import { registerCsv, registerRows } from "./registerTable";
  import {
    areaFits,
    defaultLength,
    fittingRule,
    modbusDraft as draft,
    normalizeEntry,
    ruleMaxima,
    tableFits,
  } from "./modbusDraft.svelte";

  const mapDirty = $derived(draft.isMapDirty(plc.modbusMap));
  let saveError = $state<string | null>(null);
  let copySuccess = $state(false);

  async function handleCopyMatrixConfig() {
    const rules = draft.entries.map((e) => ({
      id: e.id,
      enabled: e.enabled,
      mapping_type: e.mapping_type ?? "direct",
      mapping_type_label: typeLabel(e.mapping_type ?? "direct"),
      symbol_name: e.symbol_name,
      plc_area: e.plc_area,
      plc_area_label: areaLabel(e.plc_area),
      plc_start: e.plc_start,
      plc_bit_offset: e.plc_bit_offset,
      modbus_table: e.modbus_table,
      modbus_table_label: tableLabel(e.modbus_table),
      modbus_start: e.modbus_start,
      length: e.length,
      is_write_protected: e.is_write_protected,
      comment: e.comment,
      coverage_summary: coverageHint(e),
    }));

    const config = {
      title: t("Modbus TCP Translation Matrix Configuration"),
      protocol: "Modbus TCP",
      port: draft.port,
      identity_fallback: draft.identity,
      write_protect_mode: draft.writeMode,
      exported_at: new Date().toISOString(),
      total_rules: rules.length,
      rules,
    };

    const ok = await copyToClipboard(JSON.stringify(config, null, 2));
    if (ok) {
      copySuccess = true;
      plc.message = t("Konfiguracja reguł Modbus skopiowana do schowka jako JSON!");
      setTimeout(() => {
        copySuccess = false;
      }, 2500);
    } else {
      plc.message = t("Nie udało się skopiować do schowka");
    }
  }

  // Two effects, so that a port change keeps the edited map and the other way round.
  $effect(() => {
    draft.syncPort(plc.modbus.port);
  });
  $effect(() => {
    draft.syncMap(plc.modbusMap);
  });

  function addEntry() {
    draft.entries = [
      ...draft.entries,
      {
        id: uid("map"),
        enabled: true,
        mapping_type: "direct",
        symbol_name: "",
        plc_area: "coil",
        plc_start: 0,
        plc_bit_offset: 0,
        modbus_table: "coil",
        modbus_start: 0,
        length: 1,
        is_write_protected: false,
        comment: "",
      },
    ];
    saveError = null;
  }

  function removeEntry(id: string) {
    draft.entries = draft.entries.filter((e) => e.id !== id);
  }

  /** A change of the type or the area takes along what would not fit any more. */
  function change(e: ModbusMapEntry, patch: Partial<ModbusMapEntry>) {
    const next = { ...e, ...patch };
    if (patch.mapping_type) next.length = defaultLength(patch.mapping_type);
    const fitted = fittingRule(next, plc.memoryLimits);
    draft.entries = draft.entries.map((x) => (x.id === e.id ? fitted : x));
  }

  async function saveMap() {
    saveError = null;
    const err = await plc.saveModbusMap({
      entries: draft.entries.map((e) => normalizeEntry(e)),
      identity_fallback: draft.identity,
      write_protect_mode: draft.writeMode,
    });
    // Load here too: the backend may answer with the content seen last.
    if (err === null) draft.loadMap(plc.modbusMap);
    else saveError = err;
  }

  async function applyPort() {
    const requested = Number(draft.port) || 5020;
    await plc.setModbusPort(requested);
    if (plc.modbus.port === requested) draft.loadPort(requested);
  }

  const AREAS: MemArea[] = ["discrete", "coil", "memory_bit", "holding", "memory_word", "input_reg"];
  const TABLES: ModbusTable[] = ["coil", "discrete", "holding", "input_reg"];

  const tableLabel = (type: ModbusTable) => {
    switch (type) {
      case "coil":
        return t("0x Coils");
      case "discrete":
        return t("1x Discrete");
      case "holding":
        return t("4x Holding");
      case "input_reg":
        return t("3x Input");
    }
  };

  const typeLabel = (type: MappingType) => {
    switch (type) {
      case "direct":
        return t("Direct");
      case "bit_to_register":
        return "Bit→Reg";
      case "register_to_bit":
        return "Reg→Bit";
    }
  };

  const areaLabel = (a: MemArea) => {
    switch (a) {
      case "discrete":
        return "I";
      case "coil":
        return "Q";
      case "holding":
        return "R";
      case "input_reg":
        return "IW";
      case "memory_bit":
        return "M";
      case "memory_word":
        return "MR";
    }
  };

  function coverageHint(e: ModbusMapEntry): string {
    const type = e.mapping_type ?? "direct";
    if (type === "bit_to_register") {
      return `${areaLabel(e.plc_area)}${e.plc_start}…${e.plc_start + 15} → HR/IR ${e.modbus_start}`;
    }
    if (type === "register_to_bit") {
      return `${areaLabel(e.plc_area)}${e.plc_start} → ${tableLabel(e.modbus_table)} ${e.modbus_start}…${e.modbus_start + 15}`;
    }
    const length = e.length ?? 1;
    if (length > 1) {
      return `${areaLabel(e.plc_area)}${e.plc_start}…${e.plc_start + length - 1} ↔ ${tableLabel(e.modbus_table)} ${e.modbus_start}…${e.modbus_start + length - 1}`;
    }
    return `${areaLabel(e.plc_area)}${e.plc_start} ↔ ${tableLabel(e.modbus_table)} ${e.modbus_start}`;
  }
</script>

<div class="lad-paper">
  <div class="tia-page-header">
    <div>
      <h1>{t("Modbus TCP — Translation Matrix")}</h1>
      <p>
        {t("Enterprise mapping engine: Direct, Bit→Register, Register→Bit rules with per-address write protection. SCADA writes require both the global allow flag and a non-protected rule.")}
      </p>
    </div>
    <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:flex-start">
      <button
        type="button"
        class="tia-btn tia-btn-primary"
        title={t("Live register table of the current project's saved Modbus map")}
        onclick={() => plc.setView("regmap")}>{t("Mapa rejestrów")}</button
      >
    </div>
  </div>

  <div style="padding:12px;display:grid;gap:12px;max-width:1200px">
    <section
      style="border:1px solid var(--tia-border);background:var(--bg-card);padding:12px;border-radius:8px"
    >
      <h3 style="margin:0 0 10px;font-size:13px;color:var(--accent-text)">{t("Connection")}</h3>
      <div style="display:flex;flex-wrap:wrap;gap:12px;align-items:center">
        <label>
          {t("Port")}
          <NumberInput
            min={1}
            max={65535}
            label={t("Port")}
            style="width:90px;margin-left:6px"
            value={draft.port}
            oninput={(n) => (draft.port = n)}
          />
        </label>
        <button type="button" class="tia-btn" onclick={applyPort}>{t("Apply port")}</button>
        <div class="tia-sep" style="width:1px;height:24px;background:var(--tia-border)"></div>
        <label title={t("Modbus is read-only until this is enabled explicitly.")}>
          <input
            type="checkbox"
            checked={plc.modbus.write_enabled}
            onchange={(e) => plc.setModbusWriteEnabled(e.currentTarget.checked)}
          />
          {t("Allow SCADA writes")}
        </label>
        <label title={t("When a rule is write-protected: Strict returns exception 0x02; Silent Drop ACKs without mutating PLC.")}>
          {t("Write-protect mode")}
          <select
            bind:value={draft.writeMode}
            style="margin-left:6px"
            title={t("Applies when is_write_protected is true")}
          >
            <option value="strict">{t("Strict (exception)")}</option>
            <option value="silent_drop">{t("Silent drop")}</option>
          </select>
        </label>
        {#if plc.modbus.running}
          <span class="tia-badge modbus-on">{t("LISTENING :{0}", plc.modbus.port)}</span>
          <button type="button" class="tia-btn tia-btn-stop" onclick={() => plc.stopModbus()}
            >{t("Disable Modbus")}</button
          >
        {:else}
          <span class="tia-badge modbus-off">{t("STOPPED")}</span>
          <button type="button" class="tia-btn tia-btn-run" onclick={() => plc.startModbus()}
            >{t("Enable Modbus")}</button
          >
        {/if}
      </div>
      {#if plc.modbus.last_error}
        <p style="color:var(--tia-fault);margin:8px 0 0;font-size:12px">
          {t("Error: {0}", plc.modbus.last_error)}
        </p>
      {/if}
      <p style="margin:10px 0 0;font-size:11px;color:var(--tia-muted)">
        {t("Bind: {0} · local SCADA only by default · writes {1} · M/MR only via explicit rules (never identity fallback) · Unit ID any.", plc.modbus.bind || "127.0.0.1", plc.modbus.write_enabled ? t("enabled") : t("read-only"))}
      </p>
      {#if draft.writeMode === "silent_drop"}
        <p style="margin:8px 0 0;font-size:11px;color:var(--tia-fault)">
          {t("Warning: Silent drop ACKs protected writes without changing PLC memory — SCADA may show success while the process image is unchanged.")}
        </p>
      {/if}
    </section>

    <section>
      <div class="tia-page-header" style="border:1px solid var(--tia-border);border-bottom:none">
        <div>
          <h1 style="font-size:13px">{t("Address map (translation matrix)")}</h1>
          <p>
            {t("Enabled rows are compiled into an O(1) index. Overlapping Modbus addresses are rejected on save.")}
          </p>
        </div>
        <div class="tia-actions">
          <label style="font-size:12px;display:flex;align-items:center;gap:6px">
            <input type="checkbox" bind:checked={draft.identity} />
            {t("Identity fallback (unmapped → same index; never M/MR)")}
          </label>
          <button
            type="button"
            class="tia-btn"
            title={t("Kopiuj całą konfigurację reguł do JSON")}
            onclick={handleCopyMatrixConfig}
          >
            {copySuccess ? t("✓ Skopiowano JSON!") : t("📋 Kopiuj konfigurację (JSON)")}
          </button>
          <button
            type="button"
            class="tia-btn"
            title={t("Tabela rejestrów zapisanej mapy, dla SCADA lub Excela")}
            onclick={() =>
              downloadText("mapa-modbus.csv", registerCsv(registerRows(plc.modbusMap, plc.symbols)))}
            >{t("⬇ CSV")}</button
          >
          <button type="button" class="tia-btn" onclick={addEntry}>{t("+ Rule")}</button>
          <button type="button" class="tia-btn tia-btn-primary" onclick={saveMap}>{t("Save map")}</button>
        </div>
      </div>

      {#if saveError}
        <p
          style="margin:0;padding:8px 12px;background:var(--red-soft);color:var(--tia-fault);font-size:12px;border:1px solid var(--tia-border);border-top:none"
        >
          {t("Validation: {0}", saveError)}
        </p>
      {/if}

      {#if mapDirty}
        <p
          role="status"
          style="margin:0;padding:8px 12px;background:var(--amber-soft);font-size:12px;border:1px solid var(--tia-border);border-top:none"
        >
          {t("Unsaved changes: Modbus keeps using the saved map until you press Save map.")}
        </p>
      {/if}

      <div class="tia-table-wrap" style="padding-top:0">
        <table class="tia-table">
          <thead>
            <tr>
              <th style="width:40px">{t("On")}</th>
              <th>{t("Type")}</th>
              <th>{t("PLC area")}</th>
              <th>{t("PLC start")}</th>
              <th title={t("Bit offset inside PLC word (RegisterToBit)")}>{t("Bit off")}</th>
              <th>{t("Modbus table")}</th>
              <th>{t("MB start")}</th>
              <th title={t("Modbus span (Direct multi-point length)")}>{t("Len")}</th>
              <th title={t("Block Modbus writes to this rule")}>{t("WProt")}</th>
              <th>{t("Symbol")}</th>
              <th>{t("Description")}</th>
              <th style="width:50px"></th>
            </tr>
          </thead>
          <tbody>
            {#each draft.entries as e (e.id)}
              {@const type = e.mapping_type ?? "direct"}
              {@const most = ruleMaxima(e, plc.memoryLimits)}
              <tr>
                <td style="text-align:center">
                  <input type="checkbox" bind:checked={e.enabled} />
                </td>
                <td>
                  <select
                    value={type}
                    onchange={(ev) => change(e, { mapping_type: ev.currentTarget.value as MappingType })}
                    title={coverageHint(e)}
                  >
                    <option value="direct">{typeLabel("direct")}</option>
                    <option value="bit_to_register">{typeLabel("bit_to_register")}</option>
                    <option value="register_to_bit">{typeLabel("register_to_bit")}</option>
                  </select>
                </td>
                <td>
                  <select
                    value={e.plc_area}
                    onchange={(ev) => change(e, { plc_area: ev.currentTarget.value as MemArea })}
                  >
                    {#each AREAS as a (a)}
                      <option value={a} disabled={!areaFits(type, a)}>{areaLabel(a)}</option>
                    {/each}
                  </select>
                </td>
                <td>
                  <NumberInput
                    max={most.plcStart}
                    label={t("PLC start")}
                    style="width:72px"
                    value={e.plc_start}
                    oninput={(n) => (e.plc_start = n)}
                  />
                </td>
                <td>
                  <!-- A rule exports all 16 bits, so 0 is the only offset that saves. -->
                  <NumberInput
                    max={0}
                    label={t("Bit offset")}
                    style="width:52px"
                    value={e.plc_bit_offset}
                    oninput={(n) => (e.plc_bit_offset = n)}
                    disabled={type !== "register_to_bit" || !e.plc_bit_offset}
                    title={t("Always 0: Register→Bit exports all 16 bits")}
                  />
                </td>
                <td>
                  <select
                    value={e.modbus_table}
                    onchange={(ev) => (e.modbus_table = ev.currentTarget.value as ModbusTable)}
                  >
                    {#each TABLES as type (type)}
                      <option value={type} disabled={!tableFits(e, type)}>{tableLabel(type)}</option>
                    {/each}
                  </select>
                </td>
                <td>
                  <NumberInput
                    max={most.modbusStart}
                    label={t("Modbus start")}
                    style="width:72px"
                    value={e.modbus_start}
                    oninput={(n) => (e.modbus_start = n)}
                  />
                </td>
                <td>
                  <NumberInput
                    min={1}
                    max={type === "direct" ? most.length : 16}
                    label={t("Length")}
                    style="width:52px"
                    value={e.length}
                    oninput={(n) => (e.length = n)}
                    disabled={type !== "direct"}
                    title={t("Direct multi-point span; fixed for Bit→Reg / Reg→Bit")}
                  />
                </td>
                <td style="text-align:center">
                  <input type="checkbox" bind:checked={e.is_write_protected} />
                </td>
                <td><input bind:value={e.symbol_name} placeholder={t("optional")} style="min-width:80px" /></td>
                <td><input bind:value={e.comment} style="min-width:120px" /></td>
                <td>
                  <button type="button" class="tia-btn" onclick={() => removeEntry(e.id)}>×</button>
                </td>
              </tr>
              <tr class="hint-row">
                <td colspan="12" style="font-size:10px;color:var(--tia-muted);padding:2px 8px 8px">
                  {coverageHint(e)}
                  {#if e.is_write_protected}
                    {t("· write-protected ({0})", draft.writeMode === "silent_drop" ? t("silent drop") : t("strict"))}
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  </div>
</div>
