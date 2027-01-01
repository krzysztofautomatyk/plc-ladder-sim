/** What the frame of the application has open, and the actions that menus, toolbar and shortcuts share. */
import { t } from "../../shared/i18n/index.svelte";
import { mirror } from "../../features/mirror/mirror.svelte";
import { projectFiles } from "../../features/projects/projectFiles.svelte";
import { s7 } from "../../features/sim7/s7.svelte";
import { mcp } from "../../shared/stores/mcp.svelte";
import { plc } from "../../shared/stores/plc.svelte";

export type MenuId = "file" | "edit" | "view" | "project" | "tools" | "comm" | "help";

/** Without a loaded program the CPU stands still. */
function s7State() {
  const state = s7.on ? s7.status!.state : "stop";
  return state === "empty" ? "stop" : state;
}

class Shell {
  menu = $state<MenuId | null>(null);
  aboutOpen = $state(false);
  shortcutsOpen = $state(false);
  settingsOpen = $state(false);
  /** The Import / Export menu under its icon. */
  transferOpen = $state(false);
  quitOpen = $state(false);
  usageSearchOpen = $state(false);
  exercisesOpen = $state(false);
  /** All projects, in the order in which they were opened. */
  projectsOpen = $state(false);
  /** The program whose calls are being edited. */
  callsOf = $state<string | null>(null);
  /** The hidden file inputs; only the browser uses the one for projects. */
  blockInput = $state<HTMLInputElement>();
  projectInput = $state<HTMLInputElement>();
  plcopenInput = $state<HTMLInputElement>();

  readonly hasProject = $derived(plc.activeProjectId !== null);
  readonly dirty = $derived(plc.programDirty || plc.watchDirty);
  /** A project with a program for an S7 has one PLC, the simulated S7. Only a ladder that is open beside it has its own. */
  readonly ofS7 = $derived(!!mirror.id && plc.view !== "ladder");
  readonly runState = $derived(this.ofS7 ? s7State() : (plc.status?.run_state ?? "stop"));
  readonly running = $derived(this.ofS7 ? s7.running : this.runState === "run" || plc.status?.running === true);
  readonly canStart = $derived(!this.running && (this.ofS7 ? !s7.busy && this.runState !== "fault" && !!mirror.index?.cpus.length : !plc.busy));
  readonly canStop = $derived(this.ofS7 ? this.runState !== "stop" : this.running);
  readonly mcpRunning = $derived(mcp.status?.running === true);
  readonly mcpWaiting = $derived(mcp.waiting.length > 0);
  readonly ioText = $derived(`${plc.memoryConfig.inputs} / ${plc.memoryConfig.outputs}`);

  /** Why it cannot be started or stopped now. */
  readonly startWhy = $derived.by(() => {
    if (this.running) return t("Symulacja już pracuje");
    if (!this.ofS7) return t("Poprzednia czynność jeszcze trwa");
    if (this.runState === "fault") return t("Sterownik zatrzymał się na błędzie. Użyj Restart w menu Narzędzia.");
    return mirror.index?.cpus.length ? t("Program jest wczytywany") : t("Import nie ma sterownika z programem");
  });

  /** Runs the PLC that one looks at. An S7 program is loaded into its CPU first. */
  async start() {
    if (!this.ofS7) return void (await plc.start());
    if (!s7.on) await s7.load();
    if (s7.on && !s7.running) await s7.control("run");
  }
  async stop() {
    if (this.ofS7) await s7.control("stop");
    else await plc.stop();
  }

  /** The window of the system; in the browser its own one. */
  openProjectFile() {
    if (projectFiles.here) void projectFiles.open();
    else this.projectInput?.click();
  }

  loadBlockFile() {
    this.blockInput?.click();
  }

  async toggleModbus() {
    if (plc.modbus.running) await plc.stopModbus();
    else await plc.startModbus();
  }

  async toggleMcp() {
    if (mcp.busy) return;
    if (!mcp.status) {
      plc.setView("mcp");
      return;
    }
    if (mcp.status.running) await mcp.stop();
    else await mcp.start();
    if (mcp.error) plc.problem = t("MCP AI: {0}", mcp.error);
  }
}

export const shell = new Shell();
