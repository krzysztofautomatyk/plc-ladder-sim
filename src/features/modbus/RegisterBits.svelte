<script lang="ts">
  /** The bits of one register that packs several signals. */
  import { t } from "../../shared/i18n/index.svelte";
  import type { WaterTankRegisterRow } from "../../shared/samples/waterTankModbusMap";

  let { bits, val }: { bits: NonNullable<WaterTankRegisterRow["bits"]>; val: number | null } = $props();

  function bin16(n: number): string {
    return (n & 0xffff).toString(2).padStart(16, "0");
  }
</script>

<div class="bits">
  <div class="bin mono">
    {t("bits15…0:")}
    <strong>{val == null ? "—" : bin16(val)}</strong>
  </div>
  <table class="bit-table">
    <thead>
      <tr>
        <th>{t("Bit")}</th>
        <th>{t("Tag")}</th>
        <th>{t("Stan")}</th>
        <th>{t("Znaczenie")}</th>
      </tr>
    </thead>
    <tbody>
      {#each bits as b}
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

<style>
  table {
    border-collapse: collapse;
  }
  th {
    text-align: left;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--border);
    font-weight: 700;
    color: var(--accent-text);
  }
  td {
    vertical-align: top;
  }
  .mono {
    font-family: Consolas, monospace;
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
    font-size: 10px;
    padding: 4px 8px;
  }
  .bit-table td {
    padding: 3px 8px;
    font-size: 11px;
    border-bottom: 1px solid var(--border-subtle);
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
    background: var(--green-soft);
    color: var(--green-text);
  }
</style>
