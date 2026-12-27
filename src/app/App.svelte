<script lang="ts">
  /**
   * Application shell — TIA Portal–style layout.
   * Feature modules live under src/features/*
   */
  import { onMount } from "svelte";
  import { listenCloseRequested } from "../shared/lib/api";
  import { plc } from "../shared/stores/plc.svelte";
  import { mcp } from "../shared/stores/mcp.svelte";
  import { unsaved } from "../shared/stores/unsaved.svelte";
  import type { AppView } from "../shared/lib/types";
  import { ElementPropertiesDialog, LadderEditor } from "../features/ladder";
  import WatchPanel from "../features/watch/WatchPanel.svelte";
  import SymbolTableView from "../features/symbols/SymbolTableView.svelte";
  import ModbusConfigView from "../features/modbus/ModbusConfigView.svelte";
  import WaterTankRegisterMapView from "../features/modbus/WaterTankRegisterMapView.svelte";
  import McpView from "../features/mcp/McpView.svelte";
  import MathHelpView from "../features/docs/MathHelpView.svelte";
  import AuditPanel from "../features/audit/AuditPanel.svelte";
  import AuditBanner from "../features/audit/AuditBanner.svelte";
  import LogsView from "../features/diagnostics/LogsView.svelte";
  import MemoryView from "../features/memory/MemoryView.svelte";
  import MemoryAllocationView from "../features/memory/MemoryAllocationView.svelte";
  import AboutDialog from "./AboutDialog.svelte";
  import SavedFileNotice from "./SavedFileNotice.svelte";
  import UnsavedChangesDialog from "./UnsavedChangesDialog.svelte";
  import { onBeforeUnload, onCloseRequested, onContextMenu, reportUnsaved } from "./closeGuard";

  let fileInput: HTMLInputElement | undefined = $state();
  let treeOpen = $state(true);
  let aboutOpen = $state(false);
  let viewTabs: HTMLDivElement | undefined = $state();

  function focusActiveTab() {
    viewTabs?.querySelector<HTMLButtonElement>(".tab.active")?.focus();
  }

  onMount(() => {
    plc.init();
    plc.watchAudit();
    plc.watchModbus();
    const stopMcpWatch = mcp.watch();
    const closing = listenCloseRequested(() => void onCloseRequested());
    return () => {
      void closing.then((stop) => stop());
      stopMcpWatch();
      plc.destroy();
    };
  });

  // Derived, so that Rust hears about a change between yes and no, not about
  // every keystroke. The first run also resets the flag after a page reload.
  const anyDirty = $derived(unsaved.anyDirty);
  $effect(() => {
    void reportUnsaved(anyDirty);
  });

  const runState = $derived(plc.status?.run_state ?? "stop");
  const running = $derived(runState === "run" || plc.status?.running === true);

  async function onFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) await plc.importJsonFile(file);
    input.value = "";
  }

  const nav: { id: AppView; label: string; ico: string; group?: string }[] = [
    { id: "ladder", label: "Main [OB1]", ico: "▦", group: "Program blocks" },
    { id: "tags", label: "PLC tags", ico: "☰", group: "PLC data" },
    { id: "memory", label: "Process image", ico: "▧", group: "PLC data" },
    { id: "alloc", label: "Memory allocation", ico: "▤", group: "PLC data" },
    { id: "math", label: "Math operations", ico: "∑", group: "PLC data" },
    { id: "modbus", label: "Modbus TCP", ico: "⇄", group: "Device config" },
    { id: "regmap", label: "Mapa rejestrów", ico: "☷", group: "Device config" },
    { id: "mcp", label: "MCP (AI)", ico: "🤖", group: "Device config" },
    { id: "audit", label: "Audit trail", ico: "📋", group: "Diagnostics" },
    { id: "logs", label: "Logs", ico: "🗎", group: "Diagnostics" },
  ];

  const programTitle = $derived(plc.program.name);
  const networkCount = $derived(plc.program.rungs.length);
</script>

<svelte:window onbeforeunload={onBeforeUnload} oncontextmenu={onContextMenu} />

<div class="tia-shell">
  <div class="tia-menubar">
    <div class="brand">PLC Ladder Simulator <span>TIA-style</span></div>
    <button type="button" onclick={() => plc.loadWaterTank()}>Project</button>
    <button type="button" onclick={() => plc.pushProgram()}>Edit</button>
    <button type="button" onclick={() => (running ? plc.stop() : plc.start())}>Online</button>
    <button type="button" onclick={() => plc.setView("modbus")}>Tools</button>
    <button type="button" class="about" onclick={() => (aboutOpen = true)}>ⓘ O programie</button>
  </div>

  <div class="tia-toolbar">
    <button
      type="button"
      class="tia-btn tia-btn-run"
      disabled={running || plc.busy}
      onclick={() => plc.start()}>▶ RUN</button
    >
    <button type="button" class="tia-btn tia-btn-stop" disabled={!running} onclick={() => plc.stop()}
      >■ STOP</button
    >
    <div class="sep"></div>
    <label style="font-size:12px;display:flex;align-items:center;gap:4px;color:var(--tia-muted)">
      Cycle
      <input
        type="number"
        min="5"
        max="100"
        step="5"
        style="width:52px"
        value={plc.cycleMs}
        onchange={(e) => plc.setCycle(Number(e.currentTarget.value))}
      />
      ms
    </label>
    <span
      class="tia-badge"
      class:run={runState === "run"}
      class:stop={runState === "stop"}
      class:fault={runState === "fault"}>{runState.toUpperCase()}</span
    >
    <span class="tia-badge" class:modbus-on={plc.modbus.running} class:modbus-off={!plc.modbus.running}>
      MB {plc.modbus.running ? "ON" : "OFF"} :{plc.modbus.port}
    </span>
    {#if mcp.status}
      <button
        type="button"
        class="tia-badge"
        class:modbus-on={mcp.status.running}
        class:modbus-off={!mcp.status.running}
        class:warn={mcp.waiting.length > 0}
        style="white-space:nowrap"
        title={mcp.waiting.length > 0
          ? "Projekt od AI czeka na Twoją decyzję"
          : "Serwer MCP dla Claude i innych klientów AI"}
        onclick={() => plc.setView("mcp")}
        >{mcp.waiting.length > 0
          ? "AI: OCEŃ"
          : `MCP ${mcp.status.running ? `ON :${mcp.status.port}` : "OFF"}`}</button
      >
    {/if}
    <div class="sep"></div>
    <button
      type="button"
      class="tia-btn tia-btn-primary"
      title="Load dual-pump wet-well — primary project"
      disabled={plc.busy}
      onclick={() => plc.loadWaterTank()}>Water tank ({networkCount})</button
    >
    <button
      type="button"
      class="tia-btn"
      title="Water tank Modbus HR 100–150 register map (live)"
      onclick={() => plc.setView("regmap")}>Mapa rejestrów</button
    >
    <button
      type="button"
      class="tia-btn"
      title="Small 4-network IEC demo"
      disabled={plc.busy}
      onclick={() => plc.loadDemo()}>Demo</button
    >
    <button type="button" class="tia-btn" onclick={() => plc.exportJson()}>Export</button>
    <button type="button" class="tia-btn" onclick={() => fileInput?.click()}>Import</button>
    <button type="button" class="tia-btn" onclick={() => plc.resetMemory()}>Reset I/O</button>
    <input
      bind:this={fileInput}
      type="file"
      accept="application/json,.json"
      hidden
      onchange={onFile}
    />
    {#if plc.message}
      <span class="msg-bar" title={plc.message}>{plc.message}</span>
    {/if}
  </div>

  <div class="tia-workspace" style="grid-template-columns: {treeOpen ? '220px' : '32px'} 1fr 280px">
    <aside class="tia-tree">
      {#if treeOpen}
        <div class="tia-tree-title panel-head">
          <span>Project tree</span>
          <button
            type="button"
            class="collapse-btn"
            title="Hide project tree"
            onclick={() => (treeOpen = false)}>◀</button
          >
        </div>
        <div class="tia-tree-group">PLC_1</div>
        <div class="tia-tree-group">Programs</div>
        <button
          type="button"
          class="tia-tree-item"
          class:active={plc.view === "ladder" && programTitle.includes("Water")}
          title="Dual-pump wet-well station"
          onclick={() => plc.loadWaterTank()}
        >
          <span class="ico">💧</span>
          Water_Tank_Dual_Pump
        </button>
        <button
          type="button"
          class="tia-tree-item"
          class:active={plc.view === "ladder" && programTitle.includes("Demo")}
          title="Small start/stop demo"
          onclick={() => plc.loadDemo()}
        >
          <span class="ico">▦</span>
          Demo_Start_Stop
        </button>
        {#each nav as item, i}
          {#if item.group && (i === 0 || nav[i - 1].group !== item.group)}
            <div class="tia-tree-group">{item.group}</div>
          {/if}
          <button
            type="button"
            class="tia-tree-item"
            class:active={plc.view === item.id && item.id !== "ladder"}
            onclick={() => plc.setView(item.id)}
          >
            <span class="ico">{item.ico}</span>
            {item.label}
          </button>
        {/each}
      {:else}
        <button
          type="button"
          class="expand-strip"
          title="Show project tree"
          onclick={() => (treeOpen = true)}>▶ Project tree</button
        >
      {/if}
    </aside>

    <main class="tia-center">
      {#if plc.faultBanner}
        <p class="fault-banner" role="alert">{plc.faultBanner}</p>
      {/if}
      <AuditBanner onHide={focusActiveTab} />
      <div class="tia-center-tabs" bind:this={viewTabs}>
        <button
          type="button"
          class="tab"
          class:active={plc.view === "ladder"}
          onclick={() => plc.setView("ladder")}>Main [OB1] — LAD</button
        >
        {#if plc.view !== "ladder"}
          <button type="button" class="tab active">
            {nav.find((n) => n.id === plc.view)?.label ?? plc.view}
          </button>
        {/if}
      </div>
      <div class="tia-center-body">
        {#if plc.view === "ladder"}
          <LadderEditor />
        {:else if plc.view === "tags"}
          <SymbolTableView />
        {:else if plc.view === "memory"}
          <MemoryView />
        {:else if plc.view === "alloc"}
          <MemoryAllocationView />
        {:else if plc.view === "modbus"}
          <ModbusConfigView />
        {:else if plc.view === "regmap"}
          <WaterTankRegisterMapView />
        {:else if plc.view === "mcp"}
          <McpView />
        {:else if plc.view === "math"}
          <MathHelpView />
        {:else if plc.view === "audit"}
          <div style="height:100%;background:#fff">
            <AuditPanel />
          </div>
        {:else if plc.view === "logs"}
          <LogsView />
        {/if}
      </div>
    </main>

    <aside class="tia-right">
      <WatchPanel />
    </aside>
  </div>

  <footer class="tia-statusbar">
    <span>Scan <strong>{plc.status?.scan_count ?? 0}</strong></span>
    <span>Last <strong>{plc.status?.last_scan_us ?? 0} µs</strong></span>
    <span>Cycle <strong>{plc.cycleMs} ms</strong></span>
    <span
      >Modbus <strong
        >{plc.modbus.running ? `ON :${plc.modbus.port}` : `OFF :${plc.modbus.port}`}</strong
      ></span
    >
    <span
      >Hash <strong title={plc.status?.program_hash}
        >{(plc.status?.program_hash ?? "").slice(0, 12) || "—"}</strong
      ></span
    >
    {#if (plc.status?.fault_code ?? 0) > 0}
      <span style="color:#ffaaaa"
        >Fault {plc.status?.fault_code}: {plc.status?.fault_message}</span
      >
    {/if}
  </footer>
</div>

{#if plc.dialogOpen && plc.editingElement}
  <ElementPropertiesDialog
    element={plc.editingElement}
    open={plc.dialogOpen}
    label={plc.labelFor(plc.editingElement.id)}
    onClose={() => plc.closeElementEditor()}
    onApply={(el, label) => plc.applyElementEdit(el, label)}
  />
{/if}

<SavedFileNotice />

{#if aboutOpen}
  <AboutDialog onClose={() => (aboutOpen = false)} />
{/if}

{#if unsaved.question}
  <UnsavedChangesDialog labels={unsaved.question} onAnswer={(discard) => unsaved.answer(discard)} />
{/if}
