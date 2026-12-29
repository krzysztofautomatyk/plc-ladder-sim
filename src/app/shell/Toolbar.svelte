<script lang="ts">
  /** The most used commands, and the cycle time and I/O of the simulated PLC. */
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { REDO_KEYS, withMod } from "../../shared/lib/keys";
  import { mcp } from "../../shared/stores/mcp.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { askNewProject } from "../../features/projects/newProject.svelte";
  import { saveProjectNow } from "../../features/projects/projectActions";
  import { editorHistory } from "./history.svelte";
  import { importExport } from "./menus";
  import { shell } from "./shell.svelte";

  let ioMenu = $state.raw<{ x: number; y: number } | null>(null);

  function toggleIoMenu(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    ioMenu = ioMenu ? null : { x: box.left, y: box.bottom + 4 };
  }
</script>

<div class="app-toolbar" role="toolbar" aria-label={t("Main toolbar")}>
  <button type="button" class="tb-btn" title={t("New project ({0})", withMod("N"))} onclick={() => askNewProject()}>
    <Icon name="file-plus" size={15} /> <span class="tb-label">{t("New")}</span>
  </button>
  <button
    type="button"
    class="tb-btn"
    title={t("Open project (.plcproj) ({0})", withMod("O"))}
    onclick={() => shell.openProjectFile()}
  >
    <Icon name="folder-open" size={15} /> <span class="tb-label">{t("Open")}</span>
  </button>
  <button
    type="button"
    class="tb-btn"
    title={t("Save project ({0})", withMod("S"))}
    disabled={plc.busy || plc.applying}
    onclick={() => void saveProjectNow()}
  >
    <Icon name="save" size={15} /> <span class="tb-label">{t("Save")}</span>
  </button>

  <span class="tb-sep"></span>

  <button
    type="button"
    class="tb-btn"
    title={t("Undo ({0})", withMod("Z"))}
    aria-label={t("Undo")}
    disabled={!editorHistory.canUndo}
    onclick={() => editorHistory.undo()}
  >
    <Icon name="undo" size={15} />
  </button>
  <button
    type="button"
    class="tb-btn"
    title={t("Redo ({0})", REDO_KEYS)}
    aria-label={t("Redo")}
    disabled={!editorHistory.canRedo}
    onclick={() => editorHistory.redo()}
  >
    <Icon name="redo" size={15} />
  </button>

  <span class="tb-sep"></span>

  <button
    type="button"
    class="tb-btn run"
    title={t("Start PLC simulation")}
    disabled={shell.running || plc.busy}
    onclick={() => void plc.start()}
  >
    <Icon name="play" size={14} /> <span class="tb-label">{t("Start PLC")}</span>
  </button>
  <button
    type="button"
    class="tb-btn stop"
    title={t("Stop PLC simulation")}
    disabled={!shell.running}
    onclick={() => void plc.stop()}
  >
    <Icon name="stop" size={13} /> <span class="tb-label">{t("Stop PLC")}</span>
  </button>

  <span class="tb-sep"></span>

  <button
    type="button"
    class="tb-btn"
    class:active={plc.watchDock !== "hidden"}
    title={plc.watchDock === "hidden" ? t("Show Watch / Force panel") : t("Toggle Watch / Force panel")}
    onclick={() => plc.toggleWatchPanel()}
  >
    <Icon name="eye" size={15} /> <span class="tb-label">{t("Watch / Force")}</span>
  </button>

  <button
    type="button"
    class="tb-btn"
    class:on={plc.modbus.running}
    class:off={!plc.modbus.running}
    title={t("Modbus TCP {0} — {1}:{2} (click to toggle)", plc.modbus.running ? "ON" : "OFF", plc.modbus.bind, plc.modbus.port)}
    onclick={() => void shell.toggleModbus()}
  >
    <span class="tb-dot"></span>
    <span class="tb-label">{t("Modbus TCP: {0}", plc.modbus.running ? "ON" : "OFF")}</span>
  </button>

  <button
    type="button"
    class="tb-btn"
    class:on={shell.mcpRunning}
    class:off={!shell.mcpRunning}
    class:warn={shell.mcpWaiting}
    title={shell.mcpWaiting
      ? t("AI proposal waits for your decision — open MCP AI")
      : t("MCP AI {0}{1}", shell.mcpRunning ? "ON" : "OFF", mcp.status ? ` — ${mcp.status.url}` : "")}
    onclick={() => void shell.toggleMcp()}
  >
    <span class="tb-dot"></span>
    <span class="tb-label">{shell.mcpWaiting ? t("MCP AI: REVIEW") : t("MCP AI: {0}", shell.mcpRunning ? "ON" : "OFF")}</span>
  </button>

  <button
    type="button"
    class="tb-btn"
    class:active={plc.view === "regmap"}
    title={t("Modbus Register Map — one per project")}
    onclick={() => plc.setView("regmap")}
  >
    <Icon name="map" size={15} /> <span class="tb-label optional">{t("Modbus Map")}</span>
  </button>

  <button
    type="button"
    class="tb-btn"
    title={t("Load Demo_Start_Stop template")}
    disabled={plc.busy}
    onclick={() => void plc.loadDemo()}
  >
    <Icon name="sparkles" size={15} /> <span class="tb-label">{t("Demo")}</span>
  </button>

  <button
    type="button"
    class="tb-btn tb-io"
    title={t("Import / Export project and program")}
    aria-haspopup="menu"
    aria-expanded={ioMenu !== null}
    onclick={toggleIoMenu}
  >
    <Icon name="swap" size={15} /> <span class="tb-label optional">{t("Import/Export")}</span>
  </button>

  <button
    type="button"
    class="tb-btn"
    class:active={plc.view === "diagnostics" || plc.view === "logs"}
    title={t("Diagnostics — logs & audit trail")}
    onclick={() => plc.setView("diagnostics")}
  >
    <Icon name="activity" size={15} /> <span class="tb-label optional">{t("Diagnostics")}</span>
  </button>

  <button type="button" class="tb-btn" title={t("Help & About")} onclick={() => (shell.aboutOpen = true)}>
    <Icon name="help" size={15} /> <span class="tb-label optional">{t("Help")}</span>
  </button>

  <div class="tb-spacer"></div>

  <div class="tb-meta" title={t("Scan cycle time (5–100 ms)")}>
    <span>{t("Cycle:")}</span>
    <NumberInput
      class="cycle-input"
      min={5}
      max={100}
      step={5}
      value={plc.cycleMs}
      label={t("Cycle time in milliseconds")}
      onchange={(n) => void plc.setCycle(n)}
    />
    <span>{t("ms")}</span>
  </div>
  <div class="tb-meta" title={t("Allocated inputs / outputs")}>
    <span>I/O:</span> <strong>{shell.ioText}</strong>
  </div>
</div>

{#if ioMenu}
  <ContextMenu {...ioMenu} label={t("Import / Export")} sections={importExport()} keep=".tb-io" onClose={() => (ioMenu = null)} />
{/if}
