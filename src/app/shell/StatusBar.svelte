<script lang="ts">
  /** The state of the PLC, the servers and the project at the bottom of the window. */
  import { onMount } from "svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { messages } from "../../shared/stores/messages.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { github } from "../../features/github/github.svelte";
  import { projectFiles } from "../../features/projects/projectFiles.svelte";
  import { shell } from "./shell.svelte";

  let clockNow = $state(new Date());
  onMount(() => {
    const timer = setInterval(() => (clockNow = new Date()), 30_000);
    return () => clearInterval(timer);
  });

  const runState = $derived(shell.runState);
  const savedLabel = $derived(shell.dirty ? t("Unsaved changes") : t("Project Saved"));
  const pad = (n: number) => String(n).padStart(2, "0");
  const clockText = (d: Date) =>
    `${pad(d.getDate())}.${pad(d.getMonth() + 1)}.${d.getFullYear()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
</script>

<footer class="statusbar">
  <span class="status-item" title={t("PLC run state")}>
    <span class="status-dot" class:green={runState === "run"} class:red={runState === "fault"}></span>
    <span class:status-run={runState === "run"} class:status-fault={runState === "fault"} class:status-stop={runState === "stop"}>
      {shell.ofS7 ? t("S7: {0}", runState.toUpperCase()) : t("PLC: {0}", runState.toUpperCase())}
    </span>
  </span>
  <!-- These are of the ladder. The cycle of an S7 is in the bar of its simulation. -->
  {#if !shell.ofS7}
  <span class="status-item" title={t("Scan cycle time (5–100 ms)")}>
    <Icon name="clock" size={12} /> <span class="status-label">{t("Cycle Time:")}</span>
    <NumberInput
      class="cycle-input"
      min={5}
      max={100}
      step={5}
      value={plc.cycleMs}
      label={t("Cycle time in milliseconds")}
      onchange={(n) => void plc.setCycle(n)}
    />
    {t("ms")}
  </span>
  <span class="status-item shrinks" title={plc.program.name}>
    <Icon name="layers" size={12} /> <span class="status-label">{t("Active Program:")}</span> <strong>{plc.program.name}</strong>
  </span>
  <span class="status-item spare" title={t("Allocated inputs / outputs")}>
    <Icon name="cpu" size={12} /> I/O: <strong class="mono">{shell.ioText}</strong>
  </span>
  {/if}
  {#if (plc.status?.fault_code ?? 0) > 0}
    <span class="status-item shrinks status-fault" title={plc.status?.fault_message}>
      <span class="status-text">{t("Fault {0}: {1}", plc.status?.fault_code, plc.status?.fault_message)}</span>
    </span>
  {/if}
  <span class="status-spacer"></span>
  <span class="status-item shrinks" title={t("Modbus TCP: {0}", plc.modbus.running ? t("Connected (Port {0})", plc.modbus.port) : t("Disconnected (Port {0})", plc.modbus.port))}>
    <span class="status-dot" class:green={plc.modbus.running}></span>
    <span class="status-text">{t("Modbus TCP: {0}", plc.modbus.running ? t("Connected (Port {0})", plc.modbus.port) : t("Disconnected (Port {0})", plc.modbus.port))}</span>
  </span>
  <span class="status-item shrinks" title={t("MCP AI: {0}", shell.mcpRunning ? t("Active") : t("Inactive"))}>
    <span class="status-dot" class:green={shell.mcpRunning} class:amber={shell.mcpWaiting}></span>
    <span class="status-text">{t("MCP AI: {0}", shell.mcpRunning ? t("Active") : t("Inactive"))}</span>
  </span>
  {#if github.link}
    <button type="button" class="status-item shrinks status-link" title={github.link.full_name} onclick={() => plc.setView("github")}>
      <Icon name="github" size={12} /> <span class="status-label">GitHub:</span> <span class="status-text">{github.summary}</span>
    </button>
  {/if}
  <span class="status-item shrinks" title={projectFiles.pathOf(plc.activeProjectId) || plc.savedProjectPath || t("Project save state")}>
    {#if shell.dirty}
      <span class="status-dot amber"></span> <span class="status-text">{savedLabel}</span>
    {:else}
      <Icon name="check" size={12} /> <span class="status-text">{savedLabel}</span>
    {/if}
  </span>
  <button
    type="button"
    class="status-item status-messages"
    aria-expanded={messages.open}
    title={t("Komunikaty tej sesji")}
    aria-label={messages.unread ? t("Problemy: {0}", messages.unread) : t("Komunikaty")}
    onclick={() => messages.toggle()}
  >
    <Icon name={messages.unread ? "warning" : "info"} size={12} />
    {#if messages.unread}{messages.unread}{/if} <span class="status-label">{messages.unread ? t("Problemy") : t("Komunikaty")}</span>
  </button>
  <span class="status-item clock">{clockText(clockNow)}</span>
</footer>

<style>
  .status-link,
  .status-messages {
    border: 0;
    background: none;
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  .status-link:hover,
  .status-messages:hover {
    text-decoration: underline;
  }
</style>
