/** What the frame of the application has open, and the actions that menus, toolbar and shortcuts share. */
import { t } from "../../shared/i18n/index.svelte";
import { projectFiles } from "../../features/projects/projectFiles.svelte";
import { mcp } from "../../shared/stores/mcp.svelte";
import { plc } from "../../shared/stores/plc.svelte";

export type MenuId = "file" | "edit" | "view" | "project" | "tools" | "comm" | "help";

class Shell {
  menu = $state<MenuId | null>(null);
  aboutOpen = $state(false);
  shortcutsOpen = $state(false);
  /** The Import / Export menu under its icon. */
  transferOpen = $state(false);
  quitOpen = $state(false);
  usageSearchOpen = $state(false);
  exercisesOpen = $state(false);
  /** The program whose calls are being edited. */
  callsOf = $state<string | null>(null);
  /** The hidden file inputs; only the browser uses the one for projects. */
  blockInput = $state<HTMLInputElement>();
  projectInput = $state<HTMLInputElement>();
  plcopenInput = $state<HTMLInputElement>();

  readonly hasProject = $derived(plc.activeProjectId !== null);
  readonly dirty = $derived(plc.programDirty || plc.watchDirty);
  readonly runState = $derived(plc.status?.run_state ?? "stop");
  readonly running = $derived(this.runState === "run" || plc.status?.running === true);
  readonly mcpRunning = $derived(mcp.status?.running === true);
  readonly mcpWaiting = $derived(mcp.waiting.length > 0);
  readonly ioText = $derived(`${plc.memoryConfig.inputs} / ${plc.memoryConfig.outputs}`);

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
