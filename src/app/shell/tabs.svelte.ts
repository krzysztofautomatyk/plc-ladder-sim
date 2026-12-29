/** The open editor tabs: which there are, which one is shown, and opening and closing them. */
import { untrack } from "svelte";
import { mirror } from "../../features/mirror/mirror.svelte";
import { siemens } from "../../features/siemens/siemens.svelte";
import type { IconName } from "../../shared/components/Icon.svelte";
import type { MenuSection } from "../../shared/components/menu";
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import { withModShift } from "../../shared/lib/keys";
import type { AppView } from "../../shared/types";
import { plc } from "../../shared/stores/plc.svelte";
import { tabOrder } from "./tabOrder.svelte";

export interface TabItem {
  key: string;
  kind: "program" | "watch" | "map" | "view" | "mirror";
  id: string;
  label: string;
  icon: IconName;
  closable: boolean;
  dirty?: boolean;
}

const EXTRA_TABS = perLanguage((): Partial<Record<AppView, { id: AppView; label: string; icon: IconName }>> => ({
  tags: { id: "tags", label: t("PLC Tags"), icon: "tag" },
  memory: { id: "memory", label: t("Process Image"), icon: "cpu" },
  alloc: { id: "alloc", label: t("Memory Allocation"), icon: "memory" },
  modbus: { id: "modbus", label: "Modbus TCP", icon: "cpu" },
  mcp: { id: "mcp", label: "MCP AI", icon: "bot" },
  tia: { id: "tia", label: "TIA Portal", icon: "swap" },
  db: { id: "db", label: t("Data block"), icon: "table" },
  diagnostics: { id: "diagnostics", label: t("Diagnostics"), icon: "activity" },
  logs: { id: "logs", label: t("Logs"), icon: "terminal" },
  audit: { id: "audit", label: t("Audit Trail"), icon: "activity" },
  math: { id: "math", label: t("Math Operations"), icon: "sparkles" },
}));

/** `Motor [FC2]` in a project for Siemens. */
function blockLabel(id: string, name: string): string {
  const block = plc.controller === "siemens" ? siemens.blocks.find((b) => b.key === id) : undefined;
  return block ? `${name} [${block.kind}${block.number}]` : name;
}

class EditorTabs {
  private closed = $state<string[]>([]);
  private lastClosed: TabItem[] = [];

  /** Called once while the shell is being created. */
  follow() {
    $effect.pre(() => tabOrder.open(plc.activeProjectId ?? ""));
    // Selecting a program or a Watch table from the navigator re-opens its tab.
    $effect(() => {
      const shown = [`prog:${plc.activeProgramId}`, `watch:${plc.selectedWatchTableId ?? ""}`];
      untrack(() => {
        if (shown.some((key) => this.closed.includes(key))) this.closed = this.closed.filter((key) => !shown.includes(key));
      });
    });
  }

  readonly list = $derived.by<TabItem[]>(() => {
    const list: TabItem[] = [];
    const main = plc.mainProgram;
    if (!this.closed.includes(`prog:${main.id}`)) {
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
      if (this.closed.includes(key)) continue;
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
    for (const table of plc.watchTables) {
      const key = `watch:${table.id}`;
      if (this.closed.includes(key)) continue;
      list.push({
        key,
        kind: "watch",
        id: table.id,
        label: t("Watch — {0}", table.name),
        icon: "eye",
        closable: true,
      });
    }
    if (!this.closed.includes("map")) {
      list.push({
        key: "map",
        kind: "map",
        id: "map",
        label: t("Modbus Register Map"),
        icon: "map",
        closable: true,
      });
    }
    for (const page of mirror.tabs) {
      list.push({ key: `mirror:${page.key}`, kind: "mirror", id: page.key, label: page.label, icon: "swap", closable: true });
    }
    const extra = EXTRA_TABS()[plc.view];
    if (extra && !this.closed.includes(extra.id)) {
      list.push({
        key: extra.id,
        kind: "view",
        id: extra.id,
        label: extra.id === "db" ? siemens.openDb : t(extra.label),
        icon: extra.icon,
        closable: true,
      });
    }
    return tabOrder.sort(list);
  });

  shut(list: TabItem[]) {
    // The open one last, so that its neighbour is not shown for a moment.
    for (const tab of [...list].sort((a, b) => Number(this.isActive(a)) - Number(this.isActive(b)))) this.close(null, tab);
  }

  reopenLast() {
    const tab = this.lastClosed.pop();
    if (tab) this.activate(tab);
  }

  /** What a right click on `tab` offers. */
  menuOf(tab: TabItem): MenuSection[] {
    const at = this.list.findIndex((x) => x.key === tab.key);
    const free = (list: TabItem[]) => list.filter((x) => x.closable && !tabOrder.isPinned(x.key));
    const others = free(this.list.filter((x) => x.key !== tab.key));
    const right = free(this.list.slice(at + 1));
    const pinned = tabOrder.isPinned(tab.key);
    return [
      { items: [{ label: pinned ? t("Odepnij") : t("Przypnij"), run: () => tabOrder.pin(tab.key, !pinned) }] },
      {
        items: [
          { label: t("Zamknij"), keys: t("środkowy przycisk"), disabled: !tab.closable, run: () => this.close(null, tab) },
          { label: t("Zamknij pozostałe"), disabled: !others.length, run: () => this.shut(others) },
          { label: t("Zamknij po prawej"), disabled: !right.length, run: () => this.shut(right) },
          { label: t("Zamknij wszystkie"), disabled: !free(this.list).length, run: () => this.shut(free(this.list)) },
        ],
      },
      { items: [{ label: t("Otwórz ostatnio zamkniętą"), keys: withModShift("T"), disabled: !this.lastClosed.length, run: () => this.reopenLast() }] },
    ];
  }

  isActive(tab: TabItem): boolean {
    if (tab.kind === "program") return plc.view === "ladder" && plc.activeProgramId === tab.id;
    if (tab.kind === "watch") return plc.view === "watch" && plc.selectedWatchTableId === tab.id;
    if (tab.kind === "map") return plc.view === "regmap";
    if (tab.kind === "mirror") return plc.view === "mirror" && mirror.active === tab.id;
    return plc.view === tab.id;
  }

  reopen(key: string) {
    if (this.closed.includes(key)) this.closed = this.closed.filter((k) => k !== key);
  }

  activate(tab: TabItem) {
    this.reopen(tab.key);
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

  close(e: MouseEvent | null, tab: TabItem) {
    e?.stopPropagation();
    if (!tab.closable) return;
    this.lastClosed = [...this.lastClosed.filter((x) => x.key !== tab.key).slice(-19), tab];
    if (tab.kind === "mirror") return mirror.close(tab.id);
    this.closed = [...this.closed, tab.key];
    if (this.isActive(tab)) {
      if (tab.kind === "program") {
        const next = plc.programs.find(
          (p) => p.kind === "program" && p.id !== tab.id && !this.closed.includes(`prog:${p.id}`),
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

  add() {
    const id = plc.addProgram();
    this.reopen(`prog:${id}`);
  }
}

export const editorTabs = new EditorTabs();
