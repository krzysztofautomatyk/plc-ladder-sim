/** The open editor tabs: which there are, which one is shown, and opening and closing them. */
import { untrack } from "svelte";
import { mirror } from "../../features/mirror/mirror.svelte";
import { sessions } from "../../features/step7/session/sessions.svelte";
import { siemens } from "../../features/siemens/siemens.svelte";
import type { IconName } from "../../shared/components/Icon.svelte";
import type { MenuSection } from "../../shared/components/menu";
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import { keymap } from "../../shared/stores/keymap.svelte";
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
  github: { id: "github", label: "GitHub", icon: "github" },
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
  /** Programs, Watch tables and the map stand here once they were opened. A project begins with none. */
  private opened = $state<string[]>([]);
  private project = "";
  private lastClosed: TabItem[] = [];
  get canReopen() {
    return this.lastClosed.length > 0;
  }

  /** Called once while the shell is being created. */
  follow() {
    $effect.pre(() => {
      const project = plc.activeProjectId ?? "";
      tabOrder.open(project);
      if (project !== this.project) this.opened = [];
      this.project = project;
    });
    $effect(() => {
      const key = this.shown;
      untrack(() => this.reopen(key));
    });
  }

  /** The key of what the window shows now, if it is one of those that stay open. */
  private get shown(): string {
    if (plc.view === "ladder") return `prog:${plc.activeProgramId}`;
    if (plc.view === "watch") return `watch:${plc.selectedWatchTableId ?? ""}`;
    return plc.view === "regmap" ? "map" : "";
  }

  readonly list = $derived.by<TabItem[]>(() => {
    const list: TabItem[] = [];
    const main = plc.mainProgram;
    const open = (key: string) => key === this.shown || this.opened.includes(key);
    if (open(`prog:${main.id}`)) {
      list.push({
        key: `prog:${main.id}`,
        kind: "program",
        id: main.id,
        label: blockLabel(main.id, "Main"),
        icon: "file",
        closable: true,
      });
    }
    for (const unit of plc.programs) {
      if (unit.kind !== "program") continue;
      const key = `prog:${unit.id}`;
      if (!open(key)) continue;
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
      if (!open(key)) continue;
      list.push({
        key,
        kind: "watch",
        id: table.id,
        label: t("Watch — {0}", table.name),
        icon: "eye",
        closable: true,
      });
    }
    if (open("map")) {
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
      list.push({ key: `mirror:${page.key}`, kind: "mirror", id: page.key, label: page.label, icon: "swap", closable: true, dirty: page.key.startsWith("item:") && sessions.isDirty(Number(page.key.slice(5))) });
    }
    const extra = EXTRA_TABS()[plc.view];
    if (extra) {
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
      { items: [{ label: t("Otwórz ostatnio zamkniętą"), keys: keymap.hint("reopenTab"), disabled: !this.canReopen, run: () => this.reopenLast() }] },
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
    if (key && !this.opened.includes(key)) this.opened = [...this.opened, key];
  }

  activate(tab: TabItem) {
    if (tab.kind === "program") {
      plc.selectProgram(tab.id);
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
    const at = this.list.findIndex((x) => x.key === tab.key);
    const next = this.list[at + 1] ?? this.list[at - 1];
    const active = this.isActive(tab);
    this.opened = this.opened.filter((key) => key !== tab.key);
    if (tab.kind === "mirror") mirror.close(tab.id);
    if (!active) return;
    if (next) this.activate(next);
    else plc.setView("none");
    if (tab.kind === "watch" && plc.watchDock === "hidden") plc.setWatchDock("docked", true);
  }

  add() {
    const id = plc.addProgram();
    this.reopen(`prog:${id}`);
  }
}

export const editorTabs = new EditorTabs();
