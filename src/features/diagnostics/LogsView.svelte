<script lang="ts">
  /**
   * Diagnostics — live application log viewer (TIA-style, matches Audit trail).
   *
   * Reads the in-memory tracing ring buffer via `get_logs`, with a level filter,
   * auto-refresh, freeze-scroll, clear and copy. This is where Modbus TCP activity
   * (client connect / request / exception / disconnect) and bind errors surface,
   * so operators can diagnose connectivity without an attached console.
   */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import { saveDiagnostics } from "./saveDiagnostics";
  import { plc } from "../../shared/stores/plc.svelte";

  const levels = ["trace", "debug", "info", "warn", "error"] as const;

  let level = $state<string>("info");
  let auto = $state(true);
  let paused = $state(false);
  let scroller = $state<HTMLDivElement>();

  async function refresh() {
    await plc.refreshLogs(1000, level);
    if (!paused) {
      queueMicrotask(() => {
        if (scroller) scroller.scrollTop = scroller.scrollHeight;
      });
    }
  }

  async function clearLogs() {
    await plc.clearLogs();
  }

  async function copyAll() {
    const text = plc.logs
      .map((l) =>
        `${l.ts} ${l.level.toUpperCase().padEnd(5)} ${l.target} ${l.message} ${l.fields}`.trimEnd()
      )
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      plc.message = t("Copied {0} log lines", plc.logs.length);
    } catch {
      plc.problem = t("Clipboard unavailable");
    }
  }

  onMount(() => {
    refresh();
    const id = setInterval(() => {
      if (auto) refresh();
    }, 1000);
    return () => clearInterval(id);
  });
</script>

<div class="logs-view">
  <div class="tia-page-header">
    <div>
      <h1>{t("Logs")}</h1>
      <p>{t("Live application and Modbus TCP log. The last days are also kept in files.")}</p>
    </div>
    <div class="tia-actions">
      <label class="ctl">
        {t("Level")}
        <select bind:value={level} onchange={refresh}>
          {#each levels as l}
            <option value={l}>{l}</option>
          {/each}
        </select>
      </label>
      <label class="ctl"><input type="checkbox" bind:checked={auto} /> {t("Auto")}</label>
      <label class="ctl"><input type="checkbox" bind:checked={paused} /> {t("Freeze")}</label>
      <span class="tia-badge">{t("{0} lines", plc.logs.length)}</span>
      <Button onclick={refresh}>{t("Refresh")}</Button>
      <Button onclick={copyAll}>{t("Copy")}</Button>
      <Button onclick={() => void saveDiagnostics()}>{t("Zapisz diagnostykę…")}</Button>
      <Button onclick={clearLogs}>{t("Clear")}</Button>
    </div>
  </div>

  <div class="logs-scroll" bind:this={scroller}>
    {#if plc.logs.length === 0}
      <p class="empty">
        {t("No log lines at this level yet. Start the simulation or the Modbus slave and connect a client — connection, request and error events appear here.")}
      </p>
    {:else}
      <table class="tia-table logs-table">
        <thead>
          <tr>
            <th class="col-ts">{t("Time")}</th>
            <th class="col-lvl">{t("Level")}</th>
            <th class="col-src">{t("Source")}</th>
            <th>{t("Message")}</th>
          </tr>
        </thead>
        <tbody>
          {#each plc.logs as line (line.seq)}
            <tr>
              <td class="col-ts mono">{line.ts}</td>
              <td class="col-lvl"
                ><span class={`lvl lvl-${line.level}`}>{line.level.toUpperCase()}</span></td
              >
              <td class="col-src mono">{line.target}</td>
              <td class="msg"
                >{line.message}{#if line.fields}<span class="fields">{line.fields}</span>{/if}</td
              >
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</div>

<style>
  .logs-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--tia-paper);
  }
  .tia-actions .ctl {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--tia-muted);
  }
  .tia-actions select {
    font-size: 14px;
    padding: 2px 4px;
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
  }
  .logs-scroll {
    flex: 1;
    overflow: auto;
    padding: 8px;
  }
  .empty {
    padding: 20px;
    color: var(--tia-muted);
    font-size: 12px;
    max-width: 640px;
  }
  .logs-table {
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .logs-table td {
    vertical-align: top;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .col-ts {
    white-space: nowrap;
    width: 1%;
    color: var(--tia-muted);
  }
  .col-lvl {
    white-space: nowrap;
    width: 1%;
    text-align: center;
  }
  .col-src {
    white-space: nowrap;
    width: 1%;
    color: var(--tia-blue-dark);
  }
  .mono {
    font-family: var(--font-mono);
  }
  .fields {
    color: var(--tia-muted);
    margin-left: 6px;
  }
  .lvl {
    display: inline-block;
    min-width: 44px;
    padding: 0 4px;
    font-weight: 600;
    font-size: 14px;
    color: var(--accent-contrast);
  }
  .lvl-error {
    background: var(--red-solid);
  }
  .lvl-warn {
    background: var(--cds-support-warning);
    color: black;
  }
  .lvl-info {
    background: var(--green-solid);
  }
  .lvl-debug {
    background: var(--tia-blue-mid);
  }
  .lvl-trace {
    background: var(--cds-button-secondary);
  }
</style>
