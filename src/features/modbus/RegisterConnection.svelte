<script lang="ts">
  /** Whether a client gets through: the server and the gate of writes. */
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
</script>

<!-- Connection / write gate — ServerDeviceFailure 0x04 when writes OFF -->
<div
  class="conn"
  class:ok={plc.modbus.running && plc.modbus.write_enabled}
  class:warn={plc.modbus.running && !plc.modbus.write_enabled}
  class:off={!plc.modbus.running}
>
  <div class="conn-left">
    <span class="pill" class:on={plc.modbus.running}>
      {t("MB {0} :{1}", plc.modbus.running ? "ON" : "OFF", plc.modbus.port)}
    </span>
    <span class="pill" class:on={plc.modbus.write_enabled} class:bad={!plc.modbus.write_enabled}>
      {t("SCADA write: {0}", plc.modbus.write_enabled ? "ON" : "OFF")}
    </span>
    {#if !plc.modbus.write_enabled}
      <span class="hint-err">
        {t("FC06/16 → exception")} <strong>{t("0x04 ServerDeviceFailure")}</strong> {t("dopóki zapis wyłączony")}
      </span>
    {/if}
  </div>
  <div class="conn-actions">
    {#if !plc.modbus.running}
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => plc.startModbus()}
        >{t("Start Modbus")}</button
      >
    {:else}
      <button type="button" class="tia-btn" onclick={() => plc.stopModbus()}>{t("Stop Modbus")}</button>
    {/if}
    <label class="write-tog">
      <input
        type="checkbox"
        checked={plc.modbus.write_enabled}
        onchange={(e) => plc.setModbusWriteEnabled(e.currentTarget.checked)}
      />
      {t("Allow SCADA writes")}
    </label>
  </div>
</div>

<style>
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
    background: var(--green-soft);
    color: var(--green-text);
  }
  .pill.bad {
    background: var(--red-soft);
    color: var(--red-text);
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
</style>
