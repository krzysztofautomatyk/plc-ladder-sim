<script lang="ts">
  /**
   * Application shell — premium project-centric PLC IDE.
   * Menu · compact toolbar · Project Navigator · editor tabs · docked
   * Watch/Force · status bar. Light / Dark / System theme via central tokens.
   */
  import { onMount, untrack } from "svelte";
  import { listenCloseRequested, listenUpdateProgress } from "../shared/lib/api";
  import UpdateDialog from "../features/updates/UpdateDialog.svelte";
  import { updates } from "../features/updates/updates.svelte";
  import {
    DELETE_KEY,
    isBrowserKey,
    isMod,
    OS,
    QUIT_KEYS,
    REDO_KEYS,
    withMod,
    withModShift,
  } from "../shared/lib/keys";
  import { plc } from "../shared/stores/plc.svelte";
  import { mcp } from "../shared/stores/mcp.svelte";
  import { followClient } from "../features/mcp/follow";
  import { OF_SCENE, scene } from "../features/sim7/scene.svelte";
  import { unsaved } from "../shared/stores/unsaved.svelte";
  import type { AppView } from "../shared/lib/types";
  import { ElementPropertiesDialog, LadderEditor } from "../features/ladder";
  import { ladder } from "../features/ladder/lib/ladderEditing.svelte";
  import MainProgramView from "../features/ladder/components/MainProgramView.svelte";
  import ProgramCallsDialog from "../features/ladder/components/ProgramCallsDialog.svelte";
  import LadderDialogs from "../features/ladder/components/LadderDialogs.svelte";
  import UsageSearchDialog from "../features/ladder/components/UsageSearchDialog.svelte";
  import WatchForceView from "../features/watch/WatchForceView.svelte";
  import SymbolTableView from "../features/symbols/SymbolTableView.svelte";
  import ModbusConfigView from "../features/modbus/ModbusConfigView.svelte";
  import WaterTankRegisterMapView from "../features/modbus/WaterTankRegisterMapView.svelte";
  import McpView from "../features/mcp/McpView.svelte";
  import MirrorView from "../features/mirror/MirrorView.svelte";
  import { mirror } from "../features/mirror/mirror.svelte";
  import DbView from "../features/siemens/DbView.svelte";
  import TagTableView from "../features/siemens/TagTableView.svelte";
  import { siemens } from "../features/siemens/siemens.svelte";
  import TiaView from "../features/tia/TiaView.svelte";
  import NewProjectDialog from "./NewProjectDialog.svelte";
  import { askNewProject, newProject } from "./newProject.svelte";
  import { tia } from "../shared/stores/tia.svelte";
  import MathHelpView from "../features/docs/MathHelpView.svelte";
  import AuditPanel from "../features/audit/AuditPanel.svelte";
  import AuditBanner from "../features/audit/AuditBanner.svelte";
  import LogsView from "../features/diagnostics/LogsView.svelte";
  import DiagnosticsView from "../features/diagnostics/DiagnosticsView.svelte";
  import MemoryView from "../features/memory/MemoryView.svelte";
  import MemoryAllocationView from "../features/memory/MemoryAllocationView.svelte";
  import DialogHost from "../shared/components/DialogHost.svelte";
  import NumberInput from "../shared/components/NumberInput.svelte";
  import AboutDialog from "./AboutDialog.svelte";
  import ExportAiDialog from "../features/export/ExportAiDialog.svelte";
  import { exportAi } from "../features/export/exportAi.svelte";
  import SavedFileNotice from "./SavedFileNotice.svelte";
  import UnsavedChangesDialog from "./UnsavedChangesDialog.svelte";
  import QuitDialog from "./QuitDialog.svelte";
  import ProjectNavigator from "./ProjectNavigator.svelte";
  import { tabOrder } from "./tabOrder.svelte";
  import ContextMenu, { type MenuRequest } from "../shared/components/ContextMenu.svelte";
  import { projectFiles } from "./projectFiles.svelte";
  import Icon, { type IconName } from "../shared/components/Icon.svelte";
  import {
    onBeforeUnload,
    onCloseRequested,
    onContextMenu,
    quitApplication,
    reportUnsaved,
  } from "./closeGuard";
  import {
    askDeleteProject,
    autoSaveNow,
    saveProjectAsNow,
    saveProjectNow,
  } from "./projectActions";

  type MenuId = "file" | "edit" | "view" | "project" | "tools" | "comm" | "help";
  interface TabItem {
    key: string;
    kind: "program" | "watch" | "map" | "view" | "mirror";
    id: string;
    label: string;
    icon: IconName;
    closable: boolean;
    dirty?: boolean;
  }

  let fileInput: HTMLInputElement | undefined = $state();
  let projectFileInput: HTMLInputElement | undefined = $state();
  let menuRoot: HTMLDivElement | undefined = $state();
  let aboutOpen = $state(false);
  let quitOpen = $state(false);
  let openMenu = $state<MenuId | null>(null);
  let ioPopover = $state<{ left: number; top: number } | null>(null);
  let closedTabs = $state<string[]>([]);
  let callsDialogId = $state<string | null>(null);
  let usageSearchOpen = $state(false);
  let toastDismissed = $state("");
  let clockNow = $state(new Date());
  let draggingWatch = $state(false);
  let undoStack = $state<string[]>([]);
  let redoStack = $state<string[]>([]);
  let lastSnap = "";
  let floatDrag: { x: number; y: number; ox: number; oy: number } | null = null;

  onMount(() => {
    void projectFiles.load();
    plc.init();
    plc.watchAudit();
    plc.watchModbus();
    const stopMcpWatch = mcp.watch();
    const stopTiaWatch = tia.watch();
    const closing = listenCloseRequested(() => void onCloseRequested());
    let cancelled = false;
    let stopClosing: (() => void) | undefined;
    void Promise.resolve(closing).then((stop) => {
      if (cancelled) stop();
      else stopClosing = stop;
    });
    const stopUpdates = updates.start();
    const progress = listenUpdateProgress((done, total) => updates.progress(done, total));
    const clockTimer = setInterval(() => (clockNow = new Date()), 30_000);
    const autoTimer = setInterval(() => void autoSaveNow(), 15_000);
    const historyTimer = setInterval(sampleHistory, 600);
    return () => {
      cancelled = true;
      stopClosing?.();
      stopMcpWatch();
      stopTiaWatch();
      stopUpdates();
      void progress.then((stop) => stop());
      clearInterval(clockTimer);
      clearInterval(autoTimer);
      clearInterval(historyTimer);
      plc.destroy();
    };
  });

  // ── Theme / unsaved reporting / undo history ──────────────────────────────
  $effect(() => {
    const theme = plc.theme;
    if (typeof document !== "undefined") document.documentElement.dataset.theme = theme;
  });

  const anyDirty = $derived(unsaved.anyDirty);
  $effect(() => {
    void reportUnsaved(anyDirty);
  });
  const dirtyLabels = $derived(unsaved.dirtyLabels);

  $effect(() => {
    const id = mirror.id;
    untrack(() => void mirror.follow(id));
  });

  // An AI client with full access changes the project and the simulation as well.
  $effect(() => {
    const status = mcp.status;
    untrack(() => {
      void followClient(status);
      if (status?.scenes?.length || scene.offered) void scene.follow(status?.scenes ?? []);
    });
  });

  // The MCP server can look at a project for Siemens, so it has to know the open one.
  $effect(() => {
    tia.share(plc.controller === "siemens" && plc.activeProjectId !== null ? plc.tiaProject() : null);
  });

  $effect(() => {
    void plc.historyEpoch;
    if (typeof window === "undefined") return;
    untrack(() => {
      undoStack = [];
      redoStack = [];
      lastSnap = plc.editorSnapshot();
    });
  });

  // Record every editor change right away; reading the snapshot here must
  // track it, while the history arrays stay out of the dependency graph.
  $effect(() => {
    const snap = plc.editorSnapshot();
    if (typeof window === "undefined") return;
    untrack(() => {
      if (plc.busy || plc.applying) return;
      recordChange(snap);
    });
  });

  // Selecting a program or a Watch table from the navigator re-opens its tab.
  $effect(() => {
    if (typeof window === "undefined") return;
    const progKey = `prog:${plc.activeProgramId}`;
    const watchKey = `watch:${plc.selectedWatchTableId ?? ""}`;
    untrack(() => {
      const next = closedTabs.filter((key) => key !== progKey && key !== watchKey);
      if (next.length !== closedTabs.length) closedTabs = next;
    });
  });

  function recordChange(snap: string) {
    if (snap === lastSnap) return;
    const previous = lastSnap;
    lastSnap = snap;
    if (!previous) return;
    undoStack = [...undoStack.slice(-49), previous];
    redoStack = [];
  }

  function sampleHistory() {
    if (typeof window === "undefined" || plc.busy || plc.applying) return;
    recordChange(plc.editorSnapshot());
  }

  function undo() {
    sampleHistory();
    const previous = undoStack.at(-1);
    if (!previous) return;
    const current = plc.editorSnapshot();
    if (!plc.restoreEditorSnapshot(previous)) return;
    redoStack = [...redoStack, current];
    undoStack = undoStack.slice(0, -1);
    // The restored state can normalize the JSON; store what is shown now.
    lastSnap = plc.editorSnapshot();
    plc.message = "Undo";
  }

  function redo() {
    const next = redoStack.at(-1);
    if (!next) return;
    const current = plc.editorSnapshot();
    if (!plc.restoreEditorSnapshot(next)) return;
    undoStack = [...undoStack, current];
    redoStack = redoStack.slice(0, -1);
    lastSnap = plc.editorSnapshot();
    plc.message = "Redo";
  }

  // ── Derived shell state ───────────────────────────────────────────────────
  const runState = $derived(plc.status?.run_state ?? "stop");
  const running = $derived(runState === "run" || plc.status?.running === true);
  const activeUnit = $derived(plc.activeProgram);
  const isMain = $derived(activeUnit.kind === "main");
  const activeProject = $derived(
    plc.projects.find((p) => p.id === plc.activeProjectId) ?? null,
  );
  const hasActiveProject = $derived(plc.activeProjectId !== null);
  const mcpRunning = $derived(mcp.status?.running === true);
  const mcpWaiting = $derived(mcp.waiting.length > 0);
  const graphErrors = $derived(plc.programGraphErrors);
  const dirty = $derived(plc.programDirty || plc.watchDirty);
  const savedLabel = $derived(
    dirty
      ? "Unsaved changes"
      : plc.savedProjectAt
        ? "Project Saved"
        : "Project Saved",
  );
  const ioText = $derived(`${plc.memoryConfig.inputs} / ${plc.memoryConfig.outputs}`);
  const toastVisible = $derived(!!plc.message && plc.message !== toastDismissed);

  const EXTRA_TABS: Partial<Record<AppView, { id: AppView; label: string; icon: IconName }>> = {
    tags: { id: "tags", label: "PLC Tags", icon: "tag" },
    memory: { id: "memory", label: "Process Image", icon: "cpu" },
    alloc: { id: "alloc", label: "Memory Allocation", icon: "memory" },
    modbus: { id: "modbus", label: "Modbus TCP", icon: "cpu" },
    mcp: { id: "mcp", label: "MCP AI", icon: "bot" },
    tia: { id: "tia", label: "TIA Portal", icon: "swap" },
    db: { id: "db", label: "Data block", icon: "table" },
    diagnostics: { id: "diagnostics", label: "Diagnostics", icon: "activity" },
    logs: { id: "logs", label: "Logs", icon: "terminal" },
    audit: { id: "audit", label: "Audit Trail", icon: "activity" },
    math: { id: "math", label: "Math Operations", icon: "sparkles" },
  };

  /** `Motor [FC2]` in a project for Siemens. */
  function blockLabel(id: string, name: string): string {
    const block = plc.controller === "siemens" ? siemens.blocks.find((b) => b.key === id) : undefined;
    return block ? `${name} [${block.kind}${block.number}]` : name;
  }

  const tabs = $derived.by<TabItem[]>(() => {
    const list: TabItem[] = [];
    const main = plc.mainProgram;
    if (!closedTabs.includes(`prog:${main.id}`)) {
      list.push({
        key: `prog:${main.id}`,
        kind: "program",
        id: main.id,
        label: blockLabel(main.id, "Main"),
        icon: "file",
        closable: false,
      });
    }
    for (const unit of plc.programs) {
      if (unit.kind !== "program") continue;
      const key = `prog:${unit.id}`;
      if (closedTabs.includes(key)) continue;
      list.push({
        key,
        kind: "program",
        id: unit.id,
        label: blockLabel(unit.id, unit.name),
        icon: "layers",
        closable: true,
        dirty: plc.programDirty && plc.activeProgramId === unit.id && plc.view === "ladder",
      });
    }
    for (const t of plc.watchTables) {
      const key = `watch:${t.id}`;
      if (closedTabs.includes(key)) continue;
      list.push({
        key,
        kind: "watch",
        id: t.id,
        label: `Watch — ${t.name}`,
        icon: "eye",
        closable: true,
      });
    }
    if (!closedTabs.includes("map")) {
      list.push({
        key: "map",
        kind: "map",
        id: "map",
        label: "Modbus Register Map",
        icon: "map",
        closable: true,
      });
    }
    for (const t of mirror.tabs) {
      list.push({ key: `mirror:${t.key}`, kind: "mirror", id: t.key, label: t.label, icon: "swap", closable: true });
    }
    const extra = EXTRA_TABS[plc.view];
    if (extra && !closedTabs.includes(extra.id)) {
      list.push({
        key: extra.id,
        kind: "view",
        id: extra.id,
        label: extra.id === "db" ? siemens.openDb : extra.label,
        icon: extra.icon,
        closable: true,
      });
    }
    return tabOrder.sort(list);
  });
  $effect.pre(() => tabOrder.open(plc.activeProjectId ?? ""));

  // ── Order, pins and the menu of the tabs ──────────────────────────────────
  let tabMenu = $state.raw<MenuRequest | null>(null);
  let draggedTab = $state("");
  let dropAt = $state<{ key: string; behind: boolean } | null>(null);
  let lastClosed: TabItem[] = [];

  function shut(list: TabItem[]) {
    // The open one last, so that its neighbour is not shown for a moment.
    for (const tab of [...list].sort((a, b) => Number(tabActive(a)) - Number(tabActive(b)))) closeTab(null, tab);
  }

  function reopenLast() {
    const tab = lastClosed.pop();
    if (tab) activateTab(tab);
  }

  function showTabMenu(e: MouseEvent, tab: TabItem) {
    e.preventDefault();
    e.stopPropagation();
    const at = tabs.findIndex((t) => t.key === tab.key);
    const free = (list: TabItem[]) => list.filter((t) => t.closable && !tabOrder.isPinned(t.key));
    const others = free(tabs.filter((t) => t.key !== tab.key));
    const right = free(tabs.slice(at + 1));
    const pinned = tabOrder.isPinned(tab.key);
    tabMenu = {
      x: e.clientX,
      y: e.clientY,
      label: tab.label,
      sections: [
        { items: [{ label: pinned ? "Odepnij" : "Przypnij", run: () => tabOrder.pin(tab.key, !pinned) }] },
        {
          items: [
            { label: "Zamknij", keys: "środkowy przycisk", disabled: !tab.closable, run: () => closeTab(null, tab) },
            { label: "Zamknij pozostałe", disabled: !others.length, run: () => shut(others) },
            { label: "Zamknij po prawej", disabled: !right.length, run: () => shut(right) },
            { label: "Zamknij wszystkie", disabled: !free(tabs).length, run: () => shut(free(tabs)) },
          ],
        },
        { items: [{ label: "Otwórz ostatnio zamkniętą", keys: withModShift("T"), disabled: !lastClosed.length, run: reopenLast }] },
      ],
    };
  }

  function overTab(e: DragEvent, tab: TabItem) {
    if (!draggedTab) return;
    e.preventDefault();
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    dropAt = { key: tab.key, behind: e.clientX > box.left + box.width / 2 };
  }

  function dropTab(e: DragEvent) {
    e.preventDefault();
    if (draggedTab && dropAt) tabOrder.move(tabs.map((t) => t.key), draggedTab, dropAt.key, dropAt.behind);
    draggedTab = "";
    dropAt = null;
  }

  function tabActive(tab: TabItem): boolean {
    if (tab.kind === "program") return plc.view === "ladder" && plc.activeProgramId === tab.id;
    if (tab.kind === "watch") return plc.view === "watch" && plc.selectedWatchTableId === tab.id;
    if (tab.kind === "map") return plc.view === "regmap";
    if (tab.kind === "mirror") return plc.view === "mirror" && mirror.active === tab.id;
    return plc.view === tab.id;
  }

  function reopenTab(key: string) {
    if (closedTabs.includes(key)) closedTabs = closedTabs.filter((k) => k !== key);
  }

  function activateTab(tab: TabItem) {
    reopenTab(tab.key);
    if (tab.kind === "program") {
      plc.selectProgram(tab.id);
      if (tab.id === plc.mainProgram.id) plc.setView("ladder");
    } else if (tab.kind === "watch") {
      plc.selectedWatchTableId = tab.id;
      plc.setView("watch");
    } else if (tab.kind === "map") {
      plc.setView("regmap");
    } else if (tab.kind === "mirror") {
      mirror.open({ key: tab.id, label: tab.label });
    } else {
      plc.setView(tab.id as AppView);
    }
  }

  function closeTab(e: MouseEvent | null, tab: TabItem) {
    e?.stopPropagation();
    if (!tab.closable) return;
    lastClosed = [...lastClosed.filter((t) => t.key !== tab.key).slice(-19), tab];
    if (tab.kind === "mirror") return mirror.close(tab.id);
    closedTabs = [...closedTabs, tab.key];
    if (tabActive(tab)) {
      if (tab.kind === "program") {
        const next = plc.programs.find(
          (p) => p.kind === "program" && p.id !== tab.id && !closedTabs.includes(`prog:${p.id}`),
        );
        if (next) plc.selectProgram(next.id);
        else {
          plc.activeProgramId = plc.mainProgram.id;
          plc.setView("ladder");
        }
      } else {
        plc.setView("ladder");
        if (tab.kind === "watch" && plc.watchDock === "hidden") {
          plc.setWatchDock("docked", true);
        }
      }
    }
  }

  function addTab() {
    const id = plc.addProgram();
    reopenTab(`prog:${id}`);
  }

  // ── Menus / popovers / keyboard ───────────────────────────────────────────
  function toggleMenu(id: MenuId) {
    openMenu = openMenu === id ? null : id;
    ioPopover = null;
  }

  function onDocPointerDown(e: PointerEvent) {
    const target = e.target as Node | null;
    if (openMenu) {
      if (!(target && menuRoot?.contains(target))) openMenu = null;
    }
    if (ioPopover) {
      const el = target instanceof Element ? target.closest(".io-popover, .tb-io") : null;
      if (!el) ioPopover = null;
    }
  }

  const ladderEditMenu = $derived.by(() => {
    const open = plc.view === "ladder" && !isMain;
    const chosen = open && ladder.hasSelection;
    const edit = chosen && !ladder.readOnly;
    return [
      { label: "Cut", icon: "x", keys: withMod("X"), enabled: edit, run: () => ladder.cut() },
      { label: "Copy", icon: "copy", keys: withMod("C"), enabled: chosen, run: () => ladder.copy() },
      { label: "Paste", icon: "download", keys: withMod("V"), enabled: open && ladder.canPaste, run: () => ladder.paste() },
      { label: "Duplicate", icon: "layers", keys: withMod("D"), enabled: edit, run: () => ladder.duplicate() },
      { label: "Copies on Next Addresses…", icon: "layers", keys: withModShift("D"), enabled: open && !ladder.readOnly && plc.program.rungs.length > 0, run: () => ladder.openDialog("copies") },
      { label: "Ready Networks…", icon: "sparkles", keys: "G", enabled: open && !ladder.readOnly, run: () => ladder.openDialog("templates") },
      { label: "Delete", icon: "trash", keys: DELETE_KEY, enabled: edit, run: () => ladder.remove() },
      { label: "Why Is It Off?", icon: "help", keys: "?", enabled: open && plc.program.rungs.length > 0, run: () => ladder.askWhy() },
      { label: "Add to Watch", icon: "eye", keys: "A", enabled: chosen, run: () => ladder.addToWatch() },
      { label: "Select All", icon: "grid", keys: withMod("A"), enabled: open, run: () => ladder.selectAll() },
    ] as const;
  });

  async function runMenu(action: () => unknown | Promise<unknown>) {
    openMenu = null;
    await action();
  }

  function closeFileDialogs() {
    openMenu = null;
  }

  function onFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) void plc.importJsonFile(file);
    input.value = "";
  }

  /** The window of the system; in the browser its own one. */
  function openProjectFile() {
    if (projectFiles.here) void projectFiles.open();
    else projectFileInput?.click();
  }

  function onProjectFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) void plc.importProjectFile(file);
    input.value = "";
  }

  function onWindowKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      openMenu = null;
      ioPopover = null;
      return;
    }
    const target = e.target as HTMLElement | null;
    const typing =
      !!target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable);
    const mod = isMod(e);
    // The desktop window keeps these from the web view; see isBrowserKey.
    if (import.meta.env.PROD && isBrowserKey(e)) e.preventDefault();
    // On a Mac ⌘Q belongs to the application menu, on Windows Alt+F4 to the system.
    if (OS === "linux" && mod && e.key.toLowerCase() === "q") {
      e.preventDefault();
      openMenu = null;
      quitOpen = true;
      return;
    }
    if (mod && e.shiftKey && e.key.toLowerCase() === "t") {
      e.preventDefault();
      reopenLast();
      return;
    }
    if (mod && e.key.toLowerCase() === "s") {
      e.preventDefault();
      openMenu = null;
      if (e.shiftKey) void saveProjectAsNow();
      else void saveProjectNow();
      return;
    }
    if (mod && e.key.toLowerCase() === "f" && !e.shiftKey) {
      if (plc.activeProjectId !== null) {
        e.preventDefault();
        openMenu = null;
        if (plc.view === "mirror" && mirror.index) mirror.searching = true;
        else usageSearchOpen = true;
      }
      return;
    }
    if (mod && e.shiftKey && e.key.toLowerCase() === "f") {
      if (plc.activeProjectId === null) return;
      e.preventDefault();
      openMenu = null;
      ladder.openDialog("replace");
      return;
    }
    if (typing) return;
    if (mod && e.key.toLowerCase() === "n") {
      e.preventDefault();
      openMenu = null;
      askNewProject();
    } else if (mod && e.key.toLowerCase() === "o") {
      e.preventDefault();
      openMenu = null;
      openProjectFile();
    } else if (mod && e.key.toLowerCase() === "z") {
      e.preventDefault();
      // The pages of the simulation have a history of their own.
      const own = plc.view === "mirror" && OF_SCENE.includes(mirror.active);
      if (e.shiftKey) void (own ? scene.redo() : redo());
      else void (own ? scene.undo() : undo());
    } else if (mod && OS !== "mac" && e.key.toLowerCase() === "y") {
      e.preventDefault();
      if (plc.view === "mirror" && OF_SCENE.includes(mirror.active)) void scene.redo();
      else redo();
    }
  }

  // ── Actions ───────────────────────────────────────────────────────────────
  async function confirmQuit() {
    quitOpen = false;
    await quitApplication();
  }

  async function toggleModbus() {
    if (plc.modbus.running) await plc.stopModbus();
    else await plc.startModbus();
  }

  async function toggleMcp() {
    if (mcp.busy) return;
    if (!mcp.status) {
      plc.setView("mcp");
      return;
    }
    if (mcp.status.running) await mcp.stop();
    else await mcp.start();
    if (mcp.error) plc.message = `MCP AI: ${mcp.error}`;
  }

  function toggleIoPopover(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    ioPopover = ioPopover
      ? null
      : {
          left: Math.max(8, Math.min(r.left, (typeof window !== "undefined" ? window.innerWidth : 1200) - 250)),
          top: r.bottom + 4,
        };
  }

  function ioAction(action: () => void | Promise<unknown>) {
    ioPopover = null;
    void action();
  }

  function startWatchResize(e: PointerEvent) {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = plc.watchWidth;
    draggingWatch = true;
    const move = (ev: PointerEvent) => {
      plc.setWatchWidth(startWidth - (ev.clientX - startX));
    };
    const up = () => {
      draggingWatch = false;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  function startFloatDrag(e: PointerEvent) {
    if (plc.watchDock !== "floating") return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("button")) return;
    e.preventDefault();
    floatDrag = {
      x: e.clientX,
      y: e.clientY,
      ox: plc.watchFloating.x,
      oy: plc.watchFloating.y,
    };
    const move = (ev: PointerEvent) => {
      if (!floatDrag) return;
      plc.setWatchFloating({
        x: floatDrag.ox + ev.clientX - floatDrag.x,
        y: floatDrag.oy + ev.clientY - floatDrag.y,
      });
    };
    const up = () => {
      floatDrag = null;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  function startFloatResize(e: PointerEvent) {
    e.preventDefault();
    e.stopPropagation();
    const startX = e.clientX;
    const startY = e.clientY;
    const orig = { ...plc.watchFloating };
    const move = (ev: PointerEvent) => {
      plc.setWatchFloating({
        width: orig.width + (ev.clientX - startX),
        height: orig.height + (ev.clientY - startY),
      });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  function pad2(n: number): string {
    return String(n).padStart(2, "0");
  }
  function clockText(d: Date): string {
    return `${pad2(d.getDate())}.${pad2(d.getMonth() + 1)}.${d.getFullYear()} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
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
    {#if isMain}
      <MainProgramView />
    {:else}
      <LadderEditor />
    {/if}
  {:else if v === "watch"}
    <WatchForceView />
  {:else if v === "tags"}
    {#if plc.controller === "siemens"}<TagTableView />{:else}<SymbolTableView />{/if}
  {:else if v === "db"}
    <DbView />
  {:else if v === "mirror"}
    <MirrorView />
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
  {:else if v === "tia"}
    <TiaView />
  {:else if v === "math"}
    <MathHelpView />
  {:else if v === "audit"}
    <AuditPanel />
  {:else if v === "logs"}
    <LogsView />
  {:else if v === "diagnostics"}
    <DiagnosticsView />
  {/if}
{/snippet}

<div class="app-shell">
  <!-- Menu bar -->
  <header class="app-menubar">
    <div class="app-brand">
      <span class="app-brand-mark">PLC</span>
      <span>PLC Ladder Simulator</span>
    </div>

    <div class="app-menu-root" bind:this={menuRoot}>
      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "file"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "file"}
          onclick={() => toggleMenu("file")}>File</button
        >
        {#if openMenu === "file"}
          <div class="app-menu-drop" role="menu" aria-label="File">
            <button type="button" role="menuitem" onclick={() => runMenu(askNewProject)}>
              <Icon name="file-plus" size={14} /> New Project <span class="shortcut">{withMod("N")}</span>
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => {
                closeFileDialogs();
                openProjectFile();
              }}
            >
              <Icon name="folder-open" size={14} /> Open Project (.plcproj)…
              <span class="shortcut">{withMod("O")}</span>
            </button>
            <button
              type="button"
              role="menuitem"
              disabled={plc.busy || plc.applying}
              onclick={() => runMenu(saveProjectNow)}
            >
              <Icon name="save" size={14} /> Save Project <span class="shortcut">{withMod("S")}</span>
            </button>
            <button
              type="button"
              role="menuitem"
              disabled={plc.busy || plc.applying}
              onclick={() => runMenu(saveProjectAsNow)}
            >
              <Icon name="download" size={14} /> Save Project As…
              <span class="shortcut">{withModShift("S")}</span>
            </button>
            {#if projectFiles.projects.length}
              <div class="menu-sep"></div>
              <div class="menu-title">Ostatnie projekty</div>
              {#each projectFiles.projects.slice(0, 8) as file (file.path)}
                <button
                  type="button"
                  role="menuitem"
                  title={file.found ? file.path : `Nie ma już pliku ${file.path}`}
                  disabled={!file.found}
                  onclick={() => runMenu(() => projectFiles.open(file.path))}
                >
                  <Icon name="clock" size={14} /> {file.name}
                  <span class="shortcut">{file.path.split(/[\\/]/).at(-2) ?? ""}</span>
                </button>
              {/each}
              <div class="menu-sep"></div>
            {/if}
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.closeProject())}>
              <Icon name="x" size={14} /> Close Project
            </button>
            <div class="menu-sep"></div>
            <button type="button" role="menuitem" title="Cały program jako tekst dla ChatGPT, Claude, Gemini i innych" onclick={() => runMenu(() => exportAi.show())}>
              <Icon name="download" size={14} /> Eksport dla AI (Markdown)…
            </button>
            <div class="menu-sep"></div>
            <div class="menu-title">Aktywny blok LAD: {plc.program.name}</div>
            <button
              type="button"
              role="menuitem"
              title="Zastępuje sieci otwartego bloku siecią z pliku JSON"
              onclick={() => {
                closeFileDialogs();
                fileInput?.click();
              }}
            >
              <Icon name="upload" size={14} /> Wczytaj blok z pliku JSON…
            </button>
            <button type="button" role="menuitem" title="Tylko ten blok, bez reszty projektu" onclick={() => runMenu(() => plc.exportJson())}>
              <Icon name="download" size={14} /> Zapisz blok do JSON
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.exportBytecode())}>
              <Icon name="terminal" size={14} /> Zapisz bajtkod (hex)
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              onclick={() => {
                openMenu = null;
                quitOpen = true;
              }}
            >
              <Icon name="x" size={14} /> Quit <span class="shortcut">{QUIT_KEYS}</span>
            </button>
          </div>
        {/if}
      </div>

      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "edit"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "edit"}
          onclick={() => toggleMenu("edit")}>Edit</button
        >
        {#if openMenu === "edit"}
          <div class="app-menu-drop" role="menu" aria-label="Edit">
            <button type="button" role="menuitem" disabled={undoStack.length === 0} onclick={() => runMenu(undo)}>
              <Icon name="undo" size={14} /> Undo <span class="shortcut">{withMod("Z")}</span>
            </button>
            <button type="button" role="menuitem" disabled={redoStack.length === 0} onclick={() => runMenu(redo)}>
              <Icon name="redo" size={14} /> Redo <span class="shortcut">{REDO_KEYS}</span>
            </button>
            <div class="menu-sep"></div>
            {#each ladderEditMenu as item (item.label)}
              <button type="button" role="menuitem" disabled={!item.enabled} onclick={() => runMenu(item.run)}>
                <Icon name={item.icon} size={14} />
                {item.label} <span class="shortcut">{item.keys}</span>
              </button>
            {/each}
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              disabled={!hasActiveProject}
              title={`Szukaj użycia bitu, rejestru lub tagu w programie (${withMod("F")})`}
              onclick={() => runMenu(() => {
                usageSearchOpen = true;
              })}
            >
              <Icon name="search" size={14} /> Search usage…
              <span class="shortcut">{withMod("F")}</span>
            </button>
            <button
              type="button"
              role="menuitem"
              disabled={!hasActiveProject || ladder.readOnly}
              title="Zamień adres w sieci, w programie albo w całym projekcie"
              onclick={() => runMenu(() => ladder.openDialog("replace"))}
            >
              <Icon name="swap" size={14} /> Replace address…
              <span class="shortcut">{withModShift("F")}</span>
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => {
                plc.addProgram();
              })}
            >
              <Icon name="plus" size={14} /> New PLC Program
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => {
                if (plc.activeProgram.kind === "program") callsDialogId = plc.activeProgram.id;
              })}
            >
              <Icon name="layers" size={14} /> Program Calls…
            </button>
          </div>
        {/if}
      </div>

      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "view"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "view"}
          onclick={() => toggleMenu("view")}>View</button
        >
        {#if openMenu === "view"}
          <div class="app-menu-drop" role="menu" aria-label="View">
            <div class="menu-title">Theme</div>
            {#each ["system", "light", "dark"] as const as mode}
              <button
                type="button"
                role="menuitemradio"
                aria-checked={plc.theme === mode}
                onclick={() => runMenu(() => plc.setTheme(mode))}
              >
                <Icon name={mode === "system" ? "monitor" : mode === "light" ? "sun" : "moon"} size={14} />
                {mode === "system" ? "System Theme" : mode === "light" ? "Light Theme" : "Dark Theme"}
                {#if plc.theme === mode}<span class="check-mark">✓</span>{/if}
              </button>
            {/each}
            <div class="menu-sep"></div>
            <div class="menu-title">Watch / Force panel</div>
            {#each [["docked", "Dock right"], ["floating", "Undock (floating)"], ["hidden", "Hide"]] as const as [dock, label]}
              <button
                type="button"
                role="menuitemradio"
                aria-checked={plc.watchDock === dock}
                onclick={() => runMenu(() => plc.setWatchDock(dock))}
              >
                <Icon name={dock === "docked" ? "dock" : dock === "floating" ? "undock" : "x"} size={14} />
                {label}
                {#if plc.watchDock === dock}<span class="check-mark">✓</span>{/if}
              </button>
            {/each}
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("watch"))}
            >
              <Icon name="eye" size={14} /> Full Watch / Force View
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitemcheckbox"
              aria-checked={plc.autoSaveEnabled}
              onclick={() => runMenu(() => (plc.autoSaveEnabled = !plc.autoSaveEnabled))}
            >
              <Icon name="save" size={14} /> Auto Save
              {#if plc.autoSaveEnabled}<span class="check-mark">✓</span>{/if}
            </button>
          </div>
        {/if}
      </div>

      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "project"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "project"}
          onclick={() => toggleMenu("project")}>Project</button
        >
        {#if openMenu === "project"}
          <div class="app-menu-drop" role="menu" aria-label="Project">
            <button type="button" role="menuitem" onclick={() => runMenu(askNewProject)}>
              <Icon name="file-plus" size={14} /> New Project
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.addProgram())}>
              <Icon name="plus" size={14} /> New PLC Program
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.addWatchTable())}>
              <Icon name="eye" size={14} /> Add Watch / Force Table
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              disabled={!plc.activeProjectId}
              onclick={() => runMenu(() => plc.duplicateProject(plc.activeProjectId!))}
            >
              <Icon name="copy" size={14} /> Duplicate Project
            </button>
            <button
              type="button"
              role="menuitem"
              disabled={!plc.activeProjectId}
              onclick={() => runMenu(() => askDeleteProject(plc.activeProjectId!))}
            >
              <Icon name="trash" size={14} /> Delete Project…
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("tags"))}
            >
              <Icon name="tag" size={14} /> PLC Tags
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("memory"))}
            >
              <Icon name="cpu" size={14} /> Process Image
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("alloc"))}
            >
              <Icon name="memory" size={14} /> Memory Allocation
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("regmap"))}
            >
              <Icon name="map" size={14} /> Modbus Register Map
            </button>
          </div>
        {/if}
      </div>

      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "tools"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "tools"}
          onclick={() => toggleMenu("tools")}>Tools</button
        >
        {#if openMenu === "tools"}
          <div class="app-menu-drop" role="menu" aria-label="Tools">
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.resetMemory())}>
              <Icon name="refresh" size={14} /> Reset I/O
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("memory"))}
            >
              <Icon name="cpu" size={14} /> Process Image
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("alloc"))}
            >
              <Icon name="memory" size={14} /> Memory Allocation
            </button>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("math"))}
            >
              <Icon name="sparkles" size={14} /> Math Operations Help
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              onclick={() => runMenu(() => plc.setView("diagnostics"))}
            >
              <Icon name="activity" size={14} /> Diagnostics
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.setView("mcp"))}>
              <Icon name="bot" size={14} /> MCP AI
            </button>
          </div>
        {/if}
      </div>

      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "comm"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "comm"}
          onclick={() => toggleMenu("comm")}>Communication</button
        >
        {#if openMenu === "comm"}
          <div class="app-menu-drop" role="menu" aria-label="Communication">
            <div class="menu-title">Modbus TCP</div>
            <button type="button" role="menuitem" onclick={() => runMenu(toggleModbus)}>
              <Icon name="cpu" size={14} /> {plc.modbus.running ? "Stop Modbus TCP" : "Start Modbus TCP"}
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.setView("modbus"))}>
              <Icon name="settings" size={14} /> Modbus TCP Settings & Rules…
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.setView("regmap"))}>
              <Icon name="map" size={14} /> Modbus Register Map
            </button>
            <div class="menu-sep"></div>
            <div class="menu-title">MCP AI</div>
            <button type="button" role="menuitem" onclick={() => runMenu(toggleMcp)}>
              <Icon name="bot" size={14} /> {mcpRunning ? "Stop MCP AI Server" : "Start MCP AI Server"}
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.setView("mcp"))}>
              <Icon name="settings" size={14} /> MCP AI Settings…
            </button>
          </div>
        {/if}
      </div>

      <div class="menu-wrap">
        <button
          type="button"
          class="app-menu-btn"
          class:open={openMenu === "help"}
          aria-haspopup="menu"
          aria-expanded={openMenu === "help"}
          onclick={() => toggleMenu("help")}>Help</button
        >
        {#if openMenu === "help"}
          <div class="app-menu-drop" role="menu" aria-label="Help">
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.setView("math"))}>
              <Icon name="sparkles" size={14} /> Math & Instruction Help
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => plc.setView("diagnostics"))}>
              <Icon name="activity" size={14} /> Diagnostics
            </button>
            <div class="menu-sep"></div>
            <button
              type="button"
              role="menuitem"
              onclick={() => {
                openMenu = null;
                aboutOpen = true;
              }}
            >
              <Icon name="info" size={14} /> About PLC Ladder Simulator
            </button>
            <button type="button" role="menuitem" onclick={() => runMenu(() => updates.show(true))}>
              <Icon name="download" size={14} /> Sprawdź aktualizacje…
            </button>
          </div>
        {/if}
      </div>
    </div>

    <div class="menubar-spacer"></div>

    <div class="menubar-context">
      {#if updates.announced}
        <button type="button" class="menubar-chip update-chip" onclick={() => updates.show()}>
          <Icon name="download" size={12} /> Aktualizacja {updates.announced}
        </button>
      {/if}
      {#if hasActiveProject}
        <strong title={plc.projectName}>{plc.projectName}</strong>
        {#if activeProject && graphErrors.length > 0}
          <span class="menubar-chip" style="color:var(--red-text); border-color:var(--red)" title={graphErrors[0]}>
            <Icon name="warning" size={12} /> Call graph
          </span>
        {/if}
        <span class="menubar-chip" class:saved={!dirty} class:dirty={dirty}>
          <span class="status-dot" class:amber={dirty} class:green={!dirty}></span>
          {dirty ? "Unsaved" : "Saved"}
        </span>
      {/if}
    </div>
  </header>

  <!-- Compact toolbar -->
  <div class="app-toolbar" role="toolbar" aria-label="Main toolbar">
    <button type="button" class="tb-btn" title={`New project (${withMod("N")})`} onclick={() => askNewProject()}>
      <Icon name="file-plus" size={15} /> <span class="tb-label">New</span>
    </button>
    <button
      type="button"
      class="tb-btn"
      title={`Open project (.plcproj) (${withMod("O")})`}
      onclick={() => openProjectFile()}
    >
      <Icon name="folder-open" size={15} /> <span class="tb-label">Open</span>
    </button>
    <button
      type="button"
      class="tb-btn"
      title={`Save project (${withMod("S")})`}
      disabled={plc.busy || plc.applying}
      onclick={() => void saveProjectNow()}
    >
      <Icon name="save" size={15} /> <span class="tb-label">Save</span>
    </button>

    <span class="tb-sep"></span>

    <button
      type="button"
      class="tb-btn"
      title={`Undo (${withMod("Z")})`}
      aria-label="Undo"
      disabled={undoStack.length === 0}
      onclick={undo}
    >
      <Icon name="undo" size={15} />
    </button>
    <button
      type="button"
      class="tb-btn"
      title={`Redo (${REDO_KEYS})`}
      aria-label="Redo"
      disabled={redoStack.length === 0}
      onclick={redo}
    >
      <Icon name="redo" size={15} />
    </button>

    <span class="tb-sep"></span>

    <button
      type="button"
      class="tb-btn run"
      title="Start PLC simulation"
      disabled={running || plc.busy}
      onclick={() => void plc.start()}
    >
      <Icon name="play" size={14} /> <span class="tb-label">Start PLC</span>
    </button>
    <button
      type="button"
      class="tb-btn stop"
      title="Stop PLC simulation"
      disabled={!running}
      onclick={() => void plc.stop()}
    >
      <Icon name="stop" size={13} /> <span class="tb-label">Stop PLC</span>
    </button>

    <span class="tb-sep"></span>

    <button
      type="button"
      class="tb-btn"
      class:active={plc.watchDock !== "hidden"}
      title={plc.watchDock === "hidden" ? "Show Watch / Force panel" : "Toggle Watch / Force panel"}
      onclick={() => plc.toggleWatchPanel()}
    >
      <Icon name="eye" size={15} /> <span class="tb-label">Watch / Force</span>
    </button>

    <button
      type="button"
      class="tb-btn"
      class:on={plc.modbus.running}
      class:off={!plc.modbus.running}
      title={`Modbus TCP ${plc.modbus.running ? "ON" : "OFF"} — ${plc.modbus.bind}:${plc.modbus.port} (click to toggle)`}
      onclick={() => void toggleModbus()}
    >
      <span class="tb-dot"></span>
      <span class="tb-label">Modbus TCP: {plc.modbus.running ? "ON" : "OFF"}</span>
    </button>

    <button
      type="button"
      class="tb-btn"
      class:on={mcpRunning}
      class:off={!mcpRunning}
      class:warn={mcpWaiting}
      title={mcpWaiting
        ? "AI proposal waits for your decision — open MCP AI"
        : `MCP AI ${mcpRunning ? "ON" : "OFF"}${mcp.status ? ` — ${mcp.status.url}` : ""}`}
      onclick={() => void toggleMcp()}
    >
      <span class="tb-dot"></span>
      <span class="tb-label">{mcpWaiting ? "MCP AI: REVIEW" : `MCP AI: ${mcpRunning ? "ON" : "OFF"}`}</span>
    </button>

    <button
      type="button"
      class="tb-btn"
      class:active={plc.view === "regmap"}
      title="Modbus Register Map — one per project"
      onclick={() => plc.setView("regmap")}
    >
      <Icon name="map" size={15} /> <span class="tb-label optional">Modbus Map</span>
    </button>

    <button
      type="button"
      class="tb-btn"
      title="Load Demo_Start_Stop template"
      disabled={plc.busy}
      onclick={() => void plc.loadDemo()}
    >
      <Icon name="sparkles" size={15} /> <span class="tb-label">Demo</span>
    </button>

    <button
      type="button"
      class="tb-btn tb-io"
      title="Import / Export project and program"
      aria-haspopup="menu"
      aria-expanded={ioPopover !== null}
      onclick={toggleIoPopover}
    >
      <Icon name="swap" size={15} /> <span class="tb-label optional">Import/Export</span>
    </button>

    <button
      type="button"
      class="tb-btn"
      class:active={plc.view === "diagnostics" || plc.view === "logs"}
      title="Diagnostics — logs & audit trail"
      onclick={() => plc.setView("diagnostics")}
    >
      <Icon name="activity" size={15} /> <span class="tb-label optional">Diagnostics</span>
    </button>

    <button type="button" class="tb-btn" title="Help & About" onclick={() => (aboutOpen = true)}>
      <Icon name="help" size={15} /> <span class="tb-label optional">Help</span>
    </button>

    <div class="tb-spacer"></div>

    <div class="tb-meta" title="Scan cycle time (5–100 ms)">
      <span>Cycle:</span>
      <NumberInput
        class="cycle-input"
        min={5}
        max={100}
        step={5}
        value={plc.cycleMs}
        label="Cycle time in milliseconds"
        onchange={(n) => void plc.setCycle(n)}
      />
      <span>ms</span>
    </div>
    <div class="tb-meta" title="Allocated inputs / outputs">
      <span>I/O:</span> <strong>{ioText}</strong>
    </div>
  </div>

  <!-- Workspace -->
  <div class="app-workspace">
    <ProjectNavigator onOpenProgramCalls={(id) => (callsDialogId = id)} />

    <main class="center-column">
      {#if plc.faultBanner}
        <p class="fault-banner" role="alert">{plc.faultBanner}</p>
      {/if}
      <AuditBanner onHide={() => {
        if (typeof document !== "undefined") {
          document.querySelector<HTMLButtonElement>(".editor-tab.active")?.focus();
        }
      }} />

      {#if hasActiveProject}
        <div
          class="editor-tabs"
          role="tablist"
          tabindex="-1"
          aria-label="Open editors"
          onwheel={(e) => {
            if (!e.deltaX) e.currentTarget.scrollLeft += e.deltaY;
          }}
        >
          {#each tabs as tab (tab.key)}
            <div
              role="tab"
              class="editor-tab"
              class:active={tabActive(tab)}
              class:pinned={tabOrder.isPinned(tab.key)}
              class:dragged={draggedTab === tab.key}
              class:drop-before={dropAt?.key === tab.key && !dropAt.behind && draggedTab !== tab.key}
              class:drop-behind={dropAt?.key === tab.key && dropAt.behind && draggedTab !== tab.key}
              draggable="true"
              ondragstart={(e) => {
                draggedTab = tab.key;
                e.dataTransfer?.setData("text/plain", tab.label);
              }}
              ondragover={(e) => overTab(e, tab)}
              ondrop={dropTab}
              ondragend={() => ((draggedTab = ""), (dropAt = null))}
              oncontextmenu={(e) => showTabMenu(e, tab)}
              onauxclick={(e) => {
                if (e.button === 1) closeTab(e, tab);
              }}
              aria-selected={tabActive(tab)}
              tabindex="0"
              title={tab.label}
              onclick={() => activateTab(tab)}
              onkeydown={(e) => {
                if (e.target !== e.currentTarget) return;
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  activateTab(tab);
                }
              }}
            >
              <span class="tab-ico"><Icon name={tab.icon} size={13} /></span>
              <span class="tab-label">{tab.label}</span>
              {#if tab.dirty}<span class="tab-dot" title="Unsaved edits"></span>{/if}
              {#if tabOrder.isPinned(tab.key)}
                <button
                  type="button"
                  class="tab-close"
                  aria-label={`Odepnij ${tab.label}`}
                  title="Przypięta. Kliknij, aby odpiąć"
                  onclick={(e) => {
                    e.stopPropagation();
                    tabOrder.pin(tab.key, false);
                  }}
                >
                  <Icon name="pin" size={11} />
                </button>
              {:else if tab.closable}
                <button
                  type="button"
                  class="tab-close"
                  aria-label={`Close ${tab.label}`}
                  title={`Close ${tab.label}`}
                  onclick={(e) => closeTab(e, tab)}
                >
                  <Icon name="x" size={11} />
                </button>
              {/if}
            </div>
          {/each}
          <button
            type="button"
            class="editor-tab-add"
            title="New PLC program"
            aria-label="New PLC program"
            onclick={addTab}
          >
            <Icon name="plus" size={15} />
          </button>
        </div>

        <div class="center-body">
          {@render viewContent(plc.view)}
        </div>
      {:else}
        <div class="welcome">
          <span class="welcome-mark">PLC</span>
          <h1>PLC Ladder Simulator</h1>
          <p>
            No project is open. Choose a favorite project in the Project Navigator, open a
            <code>.plcproj</code> file, or create a new project.
          </p>
          <button type="button" class="tia-btn tia-btn-primary" onclick={() => askNewProject()}>
            <Icon name="file-plus" size={14} /> New Project
          </button>
        </div>
      {/if}
    </main>

    {#if hasActiveProject && plc.watchDock === "docked"}
      <div
        class="watch-col-resizer"
        class:dragging={draggingWatch}
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize Watch/Force panel"
        title="Drag to resize Watch / Force panel"
        onpointerdown={startWatchResize}
      ></div>
      <aside class="watch-dock" style="width:{plc.watchWidth}px" aria-label="Watch / Force panel">
        <div class="watch-dock-header">
          <span class="watch-dock-title">Watch / Force</span>
          <button
            type="button"
            class="icon-btn"
            title="Undock Watch / Force (floating)"
            aria-label="Undock Watch / Force"
            onclick={() => plc.setWatchDock("floating")}
          >
            <Icon name="undock" size={14} />
          </button>
          <button
            type="button"
            class="icon-btn"
            title="Hide Watch / Force panel"
            aria-label="Hide Watch / Force panel"
            onclick={() => plc.setWatchDock("hidden")}
          >
            <Icon name="x" size={14} />
          </button>
        </div>
        <div class="watch-dock-body">
          <WatchForceView />
        </div>
      </aside>
    {/if}

    {#if hasActiveProject && plc.watchDock === "floating"}
      <div
        class="watch-floating"
        role="dialog"
        aria-label="Floating Watch / Force panel"
        style="left:{plc.watchFloating.x}px; top:{plc.watchFloating.y}px; width:{plc.watchFloating.width}px; height:{plc.watchFloating.height}px"
      >
        <div
          class="watch-dock-header"
          role="group"
          aria-label="Floating Watch / Force window controls"
          onpointerdown={startFloatDrag}
          title="Drag to move"
        >
          <span class="watch-dock-title">Watch / Force</span>
          <button
            type="button"
            class="icon-btn"
            title="Dock Watch / Force on the right"
            aria-label="Dock Watch / Force"
            onclick={() => plc.setWatchDock("docked")}
          >
            <Icon name="dock" size={14} />
          </button>
          <button
            type="button"
            class="icon-btn"
            title="Hide Watch / Force panel"
            aria-label="Hide Watch / Force panel"
            onclick={() => plc.setWatchDock("hidden")}
          >
            <Icon name="x" size={14} />
          </button>
        </div>
        <div class="watch-float-body">
          <WatchForceView />
        </div>
        <div
          class="float-resize"
          role="presentation"
          title="Drag to resize"
          onpointerdown={startFloatResize}
        ></div>
      </div>
    {/if}

    {#if ioPopover}
      <div class="ctx-menu io-popover" role="menu" aria-label="Import / Export" style="left:{ioPopover.left}px; top:{ioPopover.top}px">
        <button type="button" role="menuitem" onclick={() => ioAction(() => openProjectFile())}>
          <Icon name="folder-open" size={14} /> Open project (.plcproj)…
        </button>
        <button type="button" role="menuitem" onclick={() => ioAction(saveProjectAsNow)}>
          <Icon name="download" size={14} /> Save project as (.plcproj)…
        </button>
        <div class="menu-sep"></div>
        <button type="button" role="menuitem" onclick={() => ioAction(() => exportAi.show())}>
          <Icon name="download" size={14} /> Eksport dla AI (Markdown)…
        </button>
        <div class="menu-sep"></div>
        <button type="button" role="menuitem" onclick={() => ioAction(() => fileInput?.click())}>
          <Icon name="upload" size={14} /> Wczytaj blok LAD z JSON…
        </button>
        <button type="button" role="menuitem" onclick={() => ioAction(() => plc.exportJson())}>
          <Icon name="download" size={14} /> Zapisz blok LAD do JSON
        </button>
        <button type="button" role="menuitem" onclick={() => ioAction(() => plc.exportBytecode())}>
          <Icon name="terminal" size={14} /> Export bytecode (hex)…
        </button>
      </div>
    {/if}
  </div>

  <!-- Status bar -->
  <footer class="statusbar">
    <span class="status-item" title="PLC run state">
      <span class="status-dot" class:green={runState === "run"} class:red={runState === "fault"}></span>
      <span class:status-run={runState === "run"} class:status-fault={runState === "fault"} class:status-stop={runState === "stop"}>
        PLC: {runState.toUpperCase()}
      </span>
    </span>
    <span class="status-item" title="Scan cycle time">
      <Icon name="clock" size={12} /> Cycle Time: <strong class="mono">{plc.cycleMs} ms</strong>
    </span>
    <span class="status-item" title="Active PLC program">
      <Icon name="layers" size={12} /> Active Program: <strong>{plc.program.name}</strong>
    </span>
    <span class="status-item" title="Allocated inputs / outputs">
      <Icon name="cpu" size={12} /> I/O: <strong class="mono">{ioText}</strong>
    </span>
    {#if (plc.status?.fault_code ?? 0) > 0}
      <span class="status-item status-fault" title={plc.status?.fault_message}>
        Fault {plc.status?.fault_code}: {plc.status?.fault_message}
      </span>
    {/if}
    <span class="status-spacer"></span>
    <span class="status-item" title="Modbus TCP server state">
      <span class="status-dot" class:green={plc.modbus.running}></span>
      Modbus TCP: {plc.modbus.running ? `Connected (Port ${plc.modbus.port})` : `Disconnected (Port ${plc.modbus.port})`}
    </span>
    <span class="status-item" title="MCP AI server state">
      <span class="status-dot" class:green={mcpRunning} class:amber={mcpWaiting}></span>
      MCP AI: {mcpRunning ? "Active" : "Inactive"}
    </span>
    <span class="status-item" title={projectFiles.pathOf(plc.activeProjectId) || plc.savedProjectPath || "Project save state"}>
      {#if dirty}
        <span class="status-dot amber"></span> {savedLabel}
      {:else}
        <Icon name="check" size={12} /> {savedLabel}
      {/if}
    </span>
    <span class="status-item clock">{clockText(clockNow)}</span>
  </footer>
</div>

{#if tabMenu}<ContextMenu {...tabMenu} onClose={() => (tabMenu = null)} />{/if}

{#if plc.message && toastVisible}
  <div class="toast-message" role="status" title={plc.message}>
    <span>{plc.message}</span>
    <button type="button" title="Dismiss message" aria-label="Dismiss message" onclick={() => (toastDismissed = plc.message)}>
      <Icon name="x" size={12} />
    </button>
  </div>
{/if}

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
  accept=".plcproj,application/json,.json"
  hidden
  onchange={onProjectFile}
/>

{#if plc.dialogOpen && plc.editingElement}
  <ElementPropertiesDialog
    element={plc.editingElement}
    label={plc.labelFor(plc.editingElement.id)}
    subtitle={`${plc.program.name}, Network ${plc.program.rungs.findIndex((r) => r.id === plc.editingRungId) + 1}`}
    onClose={() => plc.closeElementEditor()}
    onApply={(el, label, tags) => ladder.applyDialog(el, label, tags)}
  />
{/if}

<LadderDialogs />

{#if callsDialogId}
  <ProgramCallsDialog programId={callsDialogId} onClose={() => (callsDialogId = null)} />
{/if}

{#if usageSearchOpen}
  <UsageSearchDialog onClose={() => (usageSearchOpen = false)} />
{/if}

<SavedFileNotice />

{#if updates.open}
  <UpdateDialog />
{/if}

{#if exportAi.open}
  <ExportAiDialog />
{/if}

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

{#if newProject.asking}<NewProjectDialog />{/if}
<DialogHost />

{#if unsaved.question}
  <UnsavedChangesDialog labels={unsaved.question} onAnswer={(discard) => unsaved.answer(discard)} />
{/if}

<style>
  .update-chip {
    cursor: pointer;
    color: var(--accent-text);
    border-color: var(--accent);
  }
  .welcome {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    text-align: center;
    padding: 30px;
    color: var(--text-muted);
    background: var(--bg-editor);
  }
  .welcome-mark {
    display: inline-grid;
    place-items: center;
    width: 54px;
    height: 54px;
    border-radius: 15px;
    background: linear-gradient(145deg, #3b82f6, #1d4ed8);
    color: #fff;
    font-size: 14px;
    font-weight: 800;
    box-shadow: 0 8px 24px rgba(37, 99, 235, 0.3);
    margin-bottom: 8px;
  }
  .welcome h1 {
    margin: 0;
    font-size: 20px;
    color: var(--text-strong);
  }
  .welcome p {
    margin: 0 0 12px;
    max-width: 430px;
    font-size: 12px;
    line-height: 1.5;
  }
  .welcome code {
    font-family: var(--font-mono);
    background: var(--bg-card);
    border: 1px solid var(--border);
    padding: 1px 5px;
    border-radius: 4px;
    color: var(--text);
  }
  .watch-dock-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .watch-dock-body > :global(*) {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .float-resize {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 16px;
    height: 16px;
    cursor: nwse-resize;
    background: linear-gradient(135deg, transparent 50%, var(--border-strong) 50%, var(--border-strong) 60%, transparent 60%, transparent 70%, var(--border-strong) 70%, var(--border-strong) 80%, transparent 80%);
    border-bottom-right-radius: 10px;
    z-index: 5;
  }
</style>
