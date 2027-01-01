/** The commands of the window that have an icon at the top, a shortcut, or both. Their keys are in `shared/lib/keymap.ts`. */
import { github } from "../../features/github/github.svelte";
import { ladder } from "../../features/ladder/lib/ladderEditing.svelte";
import { mirror } from "../../features/mirror/mirror.svelte";
import { askNewProject } from "../../features/projects/newProject.svelte";
import { saveProjectAsNow, saveProjectNow } from "../../features/projects/projectActions";
import { OF_SCENE, scene } from "../../features/sim7/scene.svelte";
import type { IconName } from "../../shared/components/Icon.svelte";
import { onTop } from "../../features/step7/desk/desk.svelte";
import { sessions } from "../../features/step7/session/sessions.svelte";
import { t } from "../../shared/i18n/index.svelte";
import type { CommandId } from "../../shared/lib/keymap";
import { mcp } from "../../shared/stores/mcp.svelte";
import { plc } from "../../shared/stores/plc.svelte";
import { zoom } from "../../shared/stores/zoom.svelte";
import { editorHistory } from "./history.svelte";
import { shell } from "./shell.svelte";
import { side } from "./side.svelte";
import { editorTabs } from "./tabs.svelte";

export interface Command {
  name: string;
  icon: IconName;
  run: () => unknown;
  disabled?: boolean;
  /** Why it cannot be used now. */
  why?: string;
  /** What it stands at now, for the tooltip. */
  state?: string;
  /** Its view or panel is shown. */
  active?: boolean;
  /** The lamp of a server. */
  lamp?: "on" | "off" | "warn";
  tone?: "run" | "stop";
}

const NOTHING = { canUndo: false, canRedo: false, undo() {}, redo() {} };
/** What is looked at says whose history counts: a block of S7, a page of the simulation or the ladder. */
const history = () => (plc.view !== "mirror" ? editorHistory : OF_SCENE.includes(mirror.active) ? scene : (((onTop.desk || onTop.table) && sessions.current) || NOTHING));
/** While values are looked at the draft is out of sight, so nothing may change in it. */
const hidden = () => plc.view === "mirror" && !onTop.desk && !onTop.table && !!sessions.current?.dirty;
const noStep = (none: string) => (hidden() ? t("Cofanie zmian bloku działa w trybie Edycja") : none);

function search() {
  if (plc.view === "mirror" && mirror.index) mirror.searching = true;
  else shell.usageSearchOpen = true;
}

const COMMANDS: Record<CommandId, () => Command> = {
  new: () => ({ name: t("New Project"), icon: "file-plus", run: askNewProject }),
  open: () => ({ name: t("Open project"), icon: "folder-open", run: () => shell.openProjectFile() }),
  save: () => ({ name: t("Save Project"), icon: "save", disabled: plc.busy || plc.applying, run: saveProjectNow }),
  saveAs: () => ({ name: t("Save Project As…"), icon: "download", disabled: plc.busy || plc.applying, run: saveProjectAsNow }),
  undo: () => ({ name: t("Undo"), icon: "undo", disabled: !history().canUndo, why: noStep(t("Nie ma czego cofnąć")), run: () => history().undo() }),
  redo: () => ({ name: t("Redo"), icon: "redo", disabled: !history().canRedo, why: noStep(t("Nie ma czego ponowić")), run: () => history().redo() }),
  start: () => ({ name: shell.ofS7 ? t("Uruchom symulację S7") : t("Start PLC"), icon: "play", tone: "run", disabled: !shell.canStart, why: shell.startWhy, run: () => shell.start() }),
  stop: () => ({ name: shell.ofS7 ? t("Zatrzymaj symulację S7") : t("Stop PLC"), icon: "stop", tone: "stop", disabled: !shell.canStop, why: t("Symulacja nie pracuje"), run: () => shell.stop() }),
  watch: () => ({ name: t("Watch / Force panel"), icon: "eye", active: plc.watchDock !== "hidden", run: () => side.toggleWatch() }),
  modbus: () => ({
    name: t("Serwer Modbus TCP"),
    icon: "network",
    lamp: plc.modbus.running ? "on" : "off",
    state: plc.modbus.running ? t("Włączony: {0}:{1}", plc.modbus.bind, plc.modbus.port) : t("Wyłączony"),
    run: () => shell.toggleModbus(),
  }),
  mcp: () => ({
    name: t("Serwer MCP AI"),
    icon: "bot",
    lamp: shell.mcpWaiting ? "warn" : shell.mcpRunning ? "on" : "off",
    state: shell.mcpWaiting
      ? t("AI proposal waits for your decision — open MCP AI")
      : shell.mcpRunning
        ? t("Włączony: {0}", mcp.status?.url)
        : t("Wyłączony"),
    run: () => shell.toggleMcp(),
  }),
  map: () => ({ name: t("Modbus Register Map"), icon: "map", active: plc.view === "regmap", run: () => plc.setView("regmap") }),
  diagnostics: () => ({
    name: t("Diagnostics — logs & audit trail"),
    icon: "activity",
    active: plc.view === "diagnostics" || plc.view === "logs",
    run: () => plc.setView("diagnostics"),
  }),
  transfer: () => ({ name: t("Import / Export"), icon: "swap", active: shell.transferOpen, run: () => (shell.transferOpen = !shell.transferOpen) }),
  github: () => ({
    name: t("Projekt na GitHubie"),
    icon: "github",
    active: plc.view === "github",
    state: github.summary || undefined,
    run: () => plc.setView("github"),
  }),
  demo: () => ({ name: t("Load Demo_Start_Stop template"), icon: "sparkles", disabled: plc.busy, run: () => plc.loadDemo() }),
  help: () => ({ name: t("Help & About"), icon: "help", run: () => (shell.aboutOpen = true) }),
  search: () => ({ name: t("Search usage…"), icon: "search", disabled: !shell.hasProject, why: t("Najpierw otwórz projekt"), run: search }),
  replace: () => ({ name: t("Replace address…"), icon: "swap", disabled: !shell.hasProject || ladder.readOnly || plc.view === "mirror", why: plc.view === "mirror" ? t("Zamiana adresów działa w programach LAD, a nie w blokach S7") : ladder.readOnly ? t("Zatrzymaj symulację, żeby zmienić program") : t("Najpierw otwórz projekt"), run: () => ladder.openDialog("replace") }),
  reopenTab: () => ({ name: t("Otwórz ostatnio zamkniętą kartę"), icon: "file", disabled: !editorTabs.canReopen, run: () => editorTabs.reopenLast() }),
  network: () => ({ name: t("Dodaj network"), icon: "plus", disabled: !onTop.addNet, why: t("Działa w bloku S7 z sieciami otwartym do edycji"), run: () => onTop.addNet?.() }),
  apply: () => ({ name: t("Zastosuj blok"), icon: "check", disabled: !(onTop.desk || onTop.table) || !sessions.current?.dirty || sessions.busy, why: t("Otwarty blok nie ma niezastosowanych zmian"), run: () => sessions.apply() }),
  applyAll: () => ({ name: t("Zastosuj wszystkie zmienione bloki ({0})", sessions.dirty.length), icon: "check", disabled: !sessions.dirty.length || sessions.busy, why: t("Żaden blok nie ma niezastosowanych zmian"), run: () => sessions.applyAll() }),
  larger: () => ({ name: t("Powiększ okno"), icon: "plus", disabled: zoom.percent >= 200, run: () => zoom.step(1) }),
  smaller: () => ({ name: t("Pomniejsz okno"), icon: "minus", disabled: zoom.percent <= 80, run: () => zoom.step(-1) }),
  usual: () => ({ name: t("Zwykły rozmiar okna"), icon: "monitor", disabled: zoom.percent === 100, run: () => zoom.apply(100) }),
  settings: () => ({ name: t("Ustawienia aplikacji…"), icon: "settings", run: () => (shell.settingsOpen = true) }),
  shortcuts: () => ({ name: t("Skróty klawiszowe…"), icon: "keyboard", run: () => (shell.shortcutsOpen = true) }),
};

export const command = (id: CommandId): Command => COMMANDS[id]();
export const COMMAND_IDS = Object.keys(COMMANDS) as CommandId[];

/** The icons at the top of the window, in groups. */
export const QUICK: readonly (readonly CommandId[])[] = [
  ["new", "open", "save"],
  ["undo", "redo"],
  ["start", "stop"],
  ["watch", "modbus", "mcp"],
  ["map", "diagnostics", "transfer", "github", "demo", "help"],
];
