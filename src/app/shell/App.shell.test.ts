/** The premium project-centric shell: menus, toolbar, navigator, tabs and Watch panel. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {
    getAuditStatus: vi.fn(async () => ({
      ok: true,
      data: { path: null, problem: null, checked: false, break_line: null, unsaved: 0, outage: 0 },
    })),
    getMcpStatus: vi.fn(async () => ({ ok: false, error: "not asked" })),
  },
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
  listenCloseRequested: vi.fn(),
}));

const stores: Array<{ destroy: () => void }> = [];

async function shell() {
  const { render } = await import("svelte/server");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { default: App } = await import("../App.svelte");
  stores.push(plc);
  return { plc, render };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});

afterEach(() => {
  for (const store of stores.splice(0)) store.destroy();
});

describe("the application shell", () => {
  it("renders the premium menus, the quick icons and project navigator", async () => {
    const { plc, render } = await shell();
    plc.projectName = "Transport 5 Stations";
    const doc = plc.buildProjectFile();
    plc.projects = [doc];
    plc.favorites = [doc.id!];
    plc.activeProjectId = doc.id!;
    const { default: App } = await import("../App.svelte");
    const html = render(App).body.replace(/<!--.*?-->/g, "");

    for (const menu of ["File", "Edit", "View", "Project", "Tools", "Communication", "Help"]) {
      expect(html).toContain(`>${menu}</button>`);
    }
    for (const tool of [
      "New Project",
      "Open project",
      "Save Project",
      "Undo",
      "Redo",
      "Start PLC",
      "Stop PLC",
      "Watch / Force panel",
      "Serwer Modbus TCP",
      "Serwer MCP AI",
      "Modbus Register Map",
      "Diagnostics — logs &amp; audit trail",
      "Import / Export",
      "Load Demo_Start_Stop template",
      "Help &amp; About",
    ]) {
      expect(html).toContain(`aria-label="${tool}"`);
    }
    expect(html).not.toContain("app-brand");
    expect(html).toContain("Project Navigator");
    expect(html).toContain("Favorite Projects");
    expect(html).toContain("Transport 5 Stations");
    expect(html).not.toContain("Active Project");
    expect(html).toContain("nav-project-heading");
    expect(html).toContain("PLC Programs");
    expect(html).toContain("Watch / Force Tables");
    expect(html).toContain("Modbus Register Map");
    expect(html).toContain("PLC Tags");
    expect(html).toContain("Process Image");
    expect(html).toContain("Memory Allocation");
    expect(html).toContain("Main");
    expect(html).toContain("ENTRY");
    expect(html).toContain("watch-dock");
    expect(html).toContain("wf-view");
    expect(html).toContain("editor-tabs");
    expect(html).toContain("statusbar");
    // Nothing opens by itself.
    expect(html).toContain("Nic nie jest otwarte.");
    expect(html).not.toContain("editor-root");
    expect(html).toContain("Active Program:");
  });

  it("removes Online, Tools, Math Operations, Modbus TCP, MCP AI, Audit Trail and Logs from the tree", async () => {
    const { plc, render } = await shell();
    const doc = plc.buildProjectFile();
    plc.projects = [doc];
    plc.favorites = [doc.id!];
    plc.activeProjectId = doc.id!;
    const { default: App } = await import("../App.svelte");
    const html = render(App).body.replace(/<!--.*?-->/g, "");
    const navStart = html.indexOf('class="nav-panel');
    const navEnd = html.indexOf("</aside>", navStart);
    const nav = html.slice(navStart, navEnd);

    expect(nav).not.toContain("Math Operations");
    expect(nav).not.toContain("Modbus TCP");
    expect(nav).not.toContain("MCP AI");
    expect(nav).not.toContain("Audit Trail");
    expect(nav).not.toContain(">Logs<");
    expect(nav).not.toContain(">Online<");
    expect(nav).not.toContain(">Tools<");
    // Modbus backend stays reachable through the single Register Map.
    expect(nav).toContain("Modbus Register Map");
  });

  it("renders Watch/Force docked, hidden and floating with resize and restore paths", async () => {
    const { plc, render } = await shell();
    plc.watchDock = "docked";
    const { default: App } = await import("../App.svelte");

    const docked = render(App).body.replace(/<!--.*?-->/g, "");
    expect(docked).toContain("watch-dock");
    expect(docked).toContain("watch-col-resizer");
    expect(docked).toContain("Undock Watch / Force");
    expect(docked).toContain("Hide Watch / Force panel");

    plc.watchDock = "hidden";
    const hidden = render(App).body.replace(/<!--.*?-->/g, "");
    expect(hidden).not.toContain('class="watch-dock"');
    expect(hidden).not.toContain("watch-col-resizer");

    plc.watchDock = "floating";
    const floating = render(App).body.replace(/<!--.*?-->/g, "");
    expect(floating).toContain("watch-floating");
    expect(floating).toContain("Dock Watch / Force on the right");
    expect(floating).toContain("float-resize");
  });

  it("shows the Main entry-point view with real called programs", async () => {
    const { plc, render } = await shell();
    plc.mainProgram.calls = plc.programs.filter((p) => p.kind === "program").map((p) => p.id);
    plc.selectProgram(plc.mainProgram.id);
    const { default: App } = await import("../App.svelte");
    const html = render(App).body.replace(/<!--.*?-->/g, "");
    expect(html).toContain("ENTRY POINT");
    expect(html).toContain("Program execution order");
    expect(html).toContain("Mandatory project entry point");
  });
});
