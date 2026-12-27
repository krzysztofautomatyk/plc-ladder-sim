/** The shell: dynamic Programs/Watch sections, File menu, Save and split view. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../shared/lib/api", () => ({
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
  const { plc } = await import("../shared/stores/plc.svelte");
  const { default: App } = await import("./App.svelte");
  stores.push(plc);
  return { plc, html: render(App).body.replace(/<!--.*?-->/g, "") };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
});

afterEach(() => {
  for (const store of stores.splice(0)) store.destroy();
});

describe("the application shell", () => {
  it("lists the current program and Watch/Force tables in the project tree, with Save and menus", async () => {
    const { plc, html } = await shell();
    plc.program = { ...plc.program, name: "Transport_5_Stolow_Operator_v3" };
    const { html: updated } = await (async () => {
      const { render } = await import("svelte/server");
      const { default: App } = await import("./App.svelte");
      return { html: render(App).body.replace(/<!--.*?-->/g, "") };
    })();

    expect(updated).toContain("Transport_5_Stolow_Operator_v3");
    expect(updated).toContain("Watch / Force tables");
    expect(updated).toContain("Watch_Force_1");
    expect(updated).toContain("Plik");
    expect(updated).toContain("Widok");
    expect(updated).toContain("💾 Zapisz");
    expect(updated).toContain("Podziel: Program | Watch");
    expect(html).toBeTruthy();
  });

  it("renders the PLC program on the left and the Watch/Force table on the right in split mode", async () => {
    const { plc } = await shell();
    plc.splitView = true;
    plc.view = "ladder";
    const { render } = await import("svelte/server");
    const { default: App } = await import("./App.svelte");
    const html = render(App).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain('class="tia-split"');
    expect(html).toContain("tia-split-divider");
    expect(html).toContain("editor-root");
    expect(html).toContain("wf-view");
    expect(html).toContain("Zmień szerokość paneli");
    expect(html).toContain("Zamknij podział");
    expect(html.indexOf("tia-split-pane")).toBeLessThan(html.indexOf("editor-root"));
    expect(html.indexOf("editor-root")).toBeLessThan(html.indexOf("wf-view"));
  });
});
