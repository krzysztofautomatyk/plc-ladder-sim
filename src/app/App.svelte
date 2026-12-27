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
  import WatchForceView from "../features/watch/WatchForceView.svelte";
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
  import QuitDialog from "./QuitDialog.svelte";
  import {
    onBeforeUnload,
    onCloseRequested,
    onContextMenu,
    quitApplication,
    reportUnsaved,
  } from "./closeGuard";
  import { exportProjectNow, saveProjectNow } from "./projectActions";

  let fileInput: HTMLInputElement | undefined = $state();
  let projectFileInput: HTMLInputElement | undefined = $state();
  let treeOpen = $state(true);
  let aboutOpen = $state(false);
  let quitOpen = $state(false);
  let viewTabs: HTMLDivElement | undefined = $state();
  let menuRoot: HTMLDivElement | undefined = $state();
  let splitHost: HTMLDivElement | undefined = $state();
  let openMenu = $state<"file" | "view" | "online" | "tools" | "help" | null>(null);

  function focusActiveTab() {
    viewTabs?.querySelector<HTMLButtonElement>(".tab.active")?.focus();
  }

  function toggleMenu(id: typeof openMenu) {
    openMenu = openMenu === id ? null : id;
  }

  function onDocPointerDown(e: PointerEvent) {
    if (!openMenu) return;
    const target = e.target as Node | null;
    if (target && menuRoot?.contains(target)) return;
    openMenu = null;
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
  const dirtyLabels = $derived(unsaved.dirtyLabels);

  async function confirmQuit() {
    quitOpen = false;
    await quitApplication();
  }

  const runState = $derived(plc.status?.run_state ?? "stop");
  const running = $derived(runState === "run" || plc.status?.running === true);

  async function onFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) await plc.importJsonFile(file);
    input.value = "";
  }

  async function onProjectFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) await plc.importProjectFile(file);
    input.value = "";
  }

  async function runMenu(action: () => void | Promise<unknown>) {
    openMenu = null;
    await action();
  }

  function onWindowKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      openMenu = null;
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      openMenu = null;
      void saveProjectNow();
    }
  }

  const nav: { id: AppView; label: string; ico: string; group?: string }[] = [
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
  const activeWatchName = $derived(plc.currentWatchTable?.name ?? "Watch / Force");
  const savedLabel = $derived(
    plc.savedProjectAt
      ? `Zapisano ${new Date(plc.savedProjectAt).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`
      : "Projekt niezapisany",
  );
  const viewLabel = $derived(
    plc.view === "watch"
      ? `Watch / Force — ${activeWatchName}`
      : (nav.find((n) => n.id === plc.view)?.label ?? plc.view),
  );
  const viewIds: AppView[] = [
    "ladder",
    "tags",
    "memory",
    "alloc",
    "watch",
    "modbus",
    "regmap",
    "mcp",
    "audit",
    "logs",
    "math",
  ];

  function startSplitDrag(e: PointerEvent) {
    const host = splitHost;
    if (!host) return;
    e.preventDefault();
    const rect = host.getBoundingClientRect();
    if (rect.width <= 0) return;
    const move = (ev: PointerEvent) => {
      plc.setSplitRatio((ev.clientX - rect.left) / rect.width);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }
</script>

<svelte:window
  onbeforeunload={onBeforeUnload}
  oncontextmenu={onContextMenu}
  onkeydown={onWindowKey}
  onpointerdown={onDocPointerDown}
/>

{#snippet viewContent(v: AppView)}
  {#if v === "ladder"}
    <LadderEditor />
  {:else if v === "watch"}
    <WatchForceView />
  {:else if v === "tags"}
    <SymbolTableView />
  {:else if v === "memory"}
    <MemoryView />
  {:else if v === "alloc"}
    <MemoryAllocationView />
  {:else if v === "modbus"}
    <ModbusConfigView />
  {:else if v === "regmap"}
    <WaterTankRegisterMapView />
  {:else if v === "mcp"}
    <McpView />
  {:else if v === "math"}
    <MathHelpView />
  {:else if v === "audit"}
    <div style="height:100%;background:#fff">
      <AuditPanel />
    </div>
  {:else if v === "logs"}
    <LogsView />
  {/if}
{/snippet}

<div class="tia-shell">
  <div class="tia-menubar">
    <div class="brand">PLC Ladder Simulator <span>TIA-style</span></div>
    <div class="menu-root" bind:this={menuRoot}>
      <button
        type="button"
        class="menu-btn"
        class:open={openMenu === "file"}
        aria-haspopup="menu"
        aria-expanded={openMenu === "file"}
        onclick={() => toggleMenu("file")}>Plik</button
      >
      {#if openMenu === "file"}
        <div class="menu-drop" role="menu" aria-label="Plik">
          <button type="button" role="menuitem" onclick={() => runMenu(() => plc.newProject())}
            >Nowy projekt</button
          >
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              openMenu = null;
              projectFileInput?.click();
            }}>Otwórz projekt (JSON)…</button
          >
          <div class="menu-sep"></div>
          <button type="button" role="menuitem" onclick={() => runMenu(saveProjectNow)}
            >💾 Zapisz <span class="shortcut">Ctrl+S</span></button
          >
          <button type="button" role="menuitem" onclick={() => runMenu(exportProjectNow)}
            >Eksportuj projekt JSON…</button
          >
          <div class="menu-sep"></div>
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              openMenu = null;
              fileInput?.click();
            }}>Importuj program JSON…</button
          >
          <button type="button" role="menuitem" onclick={() => runMenu(() => plc.exportJson())}
            >Eksportuj program JSON…</button
          >
          <button
            type="button"
            role="menuitem"
            onclick={() => runMenu(() => plc.exportBytecode())}>Eksportuj bytecode (hex)…</button
          >
          <div class="menu-sep"></div>
          <button type="button" role="menuitem" onclick={() => runMenu(() => plc.loadWaterTank())}
            >Załaduj szablon: Water tank</button
          >
          <button type="button" role="menuitem" onclick={() => runMenu(() => plc.loadDemo())}
            >Załaduj szablon: Demo</button
          >
          <div class="menu-sep"></div>
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              openMenu = null;
              quitOpen = true;
            }}>Zakończ</button
          >
        </div>
      {/if}

      <button
        type="button"
        class="menu-btn"
        class:open={openMenu === "view"}
        aria-haspopup="menu"
        aria-expanded={openMenu === "view"}
        onclick={() => toggleMenu("view")}>Widok</button
      >
      {#if openMenu === "view"}
        <div class="menu-drop" role="menu" aria-label="Widok">
          <button
            type="button"
            role="menuitem"
            onclick={() => runMenu(() => plc.toggleSplitView())}
            >{plc.splitView ? "⊟ Zamknij podział okna" : "⊞ Podziel okno: Program | Watch"}</button
          >
          <div class="menu-sep"></div>
          {#each viewIds as id (id)}
            <button
              type="button"
              role="menuitem"
              onclick={() => {
                openMenu = null;
                if (id === "watch") plc.openWatchTable(plc.selectedWatchTableId ?? undefined);
                else plc.setView(id);
              }}>{id === "watch" ? "Watch / Force tables" : (nav.find((n) => n.id === id)?.label ?? "Main [OB1]")}</button
            >
          {/each}
        </div>
      {/if}

      <button
        type="button"
        class="menu-btn"
        class:open={openMenu === "online"}
        aria-haspopup="menu"
        aria-expanded={openMenu === "online"}
        onclick={() => toggleMenu("online")}>Online</button
      >
      {#if openMenu === "online"}
        <div class="menu-drop" role="menu" aria-label="Online">
          <button
            type="button"
            role="menuitem"
            disabled={running || plc.busy}
            onclick={() => runMenu(() => plc.start())}>▶ RUN</button
          >
          <button type="button" role="menuitem" disabled={!running} onclick={() => runMenu(() => plc.stop())}
            >■ STOP</button
          >
          <div class="menu-sep"></div>
          <button
            type="button"
            role="menuitem"
            onclick={() => runMenu(() => plc.resetMemory())}>Reset I/O</button
          >
        </div>
      {/if}

      <button
        type="button"
        class="menu-btn"
        class:open={openMenu === "tools"}
        aria-haspopup="menu"
        aria-expanded={openMenu === "tools"}
        onclick={() => toggleMenu("tools")}>Narzędzia</button
      >
      {#if openMenu === "tools"}
        <div class="menu-drop" role="menu" aria-label="Narzędzia">
          <button
            type="button"
            role="menuitem"
            onclick={() => runMenu(() => { plc.addWatchTable(); })}>+ Nowa tabela Watch / Force</button
          >
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              openMenu = null;
              plc.setView("regmap");
            }}>Mapa rejestrów</button
          >
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              openMenu = null;
              plc.setView("mcp");
            }}>MCP (AI)</button
          >
          <div class="menu-sep"></div>
          <button type="button" role="menuitem" onclick={() => runMenu(() => plc.resetMemory())}
            >Reset I/O</button
          >
        </div>
      {/if}

      <button
        type="button"
        class="menu-btn"
        class:open={openMenu === "help"}
        aria-haspopup="menu"
        aria-expanded={openMenu === "help"}
        onclick={() => toggleMenu("help")}>Pomoc</button
      >
      {#if openMenu === "help"}
        <div class="menu-drop" role="menu" aria-label="Pomoc">
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              openMenu = null;
              aboutOpen = true;
            }}>ⓘ O programie</button
          >
        </div>
      {/if}
    </div>
    <span class="menu-saved" title={plc.savedProjectPath || "Zapisz projekt, aby wrócił po ponownym otwarciu"}>
      {plc.programDirty || plc.watchDirty ? "● " : ""}{savedLabel}
    </span>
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
      class="tia-btn"
      class:split-on={plc.splitView}
      title="Podziel okno: program PLC po lewej, tabela Watch/Force po prawej (można przeciągać granicę)"
      onclick={() => plc.toggleSplitView()}>{plc.splitView ? "⊟ Zamknij podział" : "⊞ Podziel: Program | Watch"}</button
    >
    <button
      type="button"
      class="tia-btn tia-btn-primary"
      title="Zapisz cały projekt (program, tagi, mapę, alokację, tabele Watch/Force, kolory, dostęp, układ okna) — wróci po ponownym otwarciu"
      disabled={plc.busy || plc.applying}
      onclick={() => void saveProjectNow()}>💾 Zapisz</button
    >
    <button
      type="button"
      class="tia-btn"
      title="Load dual-pump wet-well — template"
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
      title="Small 4-network IEC demo — template"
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
    <input
      bind:this={projectFileInput}
      type="file"
      accept="application/json,.json"
      hidden
      onchange={onProjectFile}
    />
    {#if plc.message}
      <span class="msg-bar" title={plc.message}>{plc.message}</span>
    {/if}
  </div>

  <div class="tia-workspace" style="grid-template-columns: {treeOpen ? '240px' : '32px'} 1fr">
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
          class:active={plc.view === "ladder"}
          title={`Bieżący program: ${programTitle} · ${networkCount} sieci`}
          onclick={() => plc.setView("ladder")}
        >
          <span class="ico">▦</span>
          <span class="tree-label">{programTitle}</span>
          {#if plc.programDirty}<span class="tree-dirty" title="Niezapisane zmiany">●</span>{/if}
        </button>
        {#if programTitle !== "Water_Tank_Dual_Pump"}
          <button
            type="button"
            class="tia-tree-item template"
            title="Dual-pump wet-well — szablon"
            onclick={() => plc.loadWaterTank()}
          >
            <span class="ico">💧</span>
            <span class="tree-label">Water_Tank_Dual_Pump</span>
          </button>
        {/if}
        {#if programTitle !== "Demo_Start_Stop"}
          <button
            type="button"
            class="tia-tree-item template"
            title="Small start/stop demo — szablon"
            onclick={() => plc.loadDemo()}
          >
            <span class="ico">▦</span>
            <span class="tree-label">Demo_Start_Stop</span>
          </button>
        {/if}

        <div class="tia-tree-group tree-group-row">
          <span>Watch / Force tables</span>
          <button
            type="button"
            class="tree-add"
            title="Nowa tabela Watch/Force"
            onclick={() => plc.addWatchTable()}>+</button
          >
        </div>
        {#each plc.watchTables as t (t.id)}
          <button
            type="button"
            class="tia-tree-item"
            class:active={(plc.splitView || plc.view === "watch") &&
              plc.selectedWatchTableId === t.id}
            title={`${t.name} · ${t.columns} kolumn · ${t.sections.length} sekcji${plc.splitView ? " · prawy panel" : ""}`}
            onclick={() => plc.openWatchTable(t.id)}
          >
            <span class="ico">👁</span>
            <span class="tree-label">{t.name || "(bez nazwy)"}</span>
            <span class="tree-badge">{t.columns}</span>
          </button>
        {/each}

        {#each nav as item, i}
          {#if item.group && (i === 0 || nav[i - 1].group !== item.group)}
            <div class="tia-tree-group">{item.group}</div>
          {/if}
          <button
            type="button"
            class="tia-tree-item"
            class:active={plc.view === item.id}
            onclick={() => plc.setView(item.id)}
          >
            <span class="ico">{item.ico}</span>
            <span class="tree-label">{item.label}</span>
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
          onclick={() => plc.setView("ladder")}>Main [OB1] — LAD · {programTitle}</button
        >
        {#if plc.view !== "ladder"}
          <button type="button" class="tab active">
            {viewLabel}
          </button>
        {/if}
      </div>
      <div class="tia-center-body">
        {#if plc.splitView}
          <div class="tia-split" bind:this={splitHost}>
            <div class="tia-split-pane" style="width:{plc.splitRatio * 100}%">
              {@render viewContent(plc.view === "watch" ? "ladder" : plc.view)}
            </div>
            <div
              class="tia-split-divider"
              role="separator"
              aria-orientation="vertical"
              aria-label="Zmień szerokość paneli"
              title="Przeciągnij, aby zmienić proporcje okna"
              onpointerdown={startSplitDrag}
            ></div>
            <div class="tia-split-pane tia-split-right">
              <WatchForceView />
            </div>
          </div>
        {:else}
          {@render viewContent(plc.view)}
        {/if}
      </div>
    </main>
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

{#if quitOpen}
  <QuitDialog
    labels={dirtyLabels}
    onCancel={() => (quitOpen = false)}
    onConfirm={() => void confirmQuit()}
  />
{/if}

{#if unsaved.question}
  <UnsavedChangesDialog labels={unsaved.question} onAnswer={(discard) => unsaved.answer(discard)} />
{/if}
