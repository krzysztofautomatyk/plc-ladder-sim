/**
 * The audit warning in the whole window: its place between the FAULT banner and
 * the view tabs, and what stays when there is nothing to say.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AuditStatus, SimStatus } from "../../shared/types";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {
    getAuditStatus: vi.fn(),
    getStartNotices: vi.fn(async () => ({ ok: false, error: "not asked here" })),
    getAutostart: vi.fn(async () => ({ ok: true, data: null })),
    getMcpStatus: vi.fn(async () => ({ ok: false, error: "not asked here" })),
    tiaRequests: vi.fn(async () => ({ ok: false, error: "not asked here" })),
  },
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
  listenCloseRequested: vi.fn(),
  listenUpdateProgress: vi.fn(async () => () => {}),
  listenTiaStage: vi.fn(async () => () => {}),
}));

/** What the components would run in a window; rendering to HTML mounts nothing. */
const onMountCalls = vi.hoisted(() => [] as Array<() => unknown>);
vi.mock("svelte", async (original) => ({
  ...(await original<typeof import("svelte")>()),
  onMount: (run: () => unknown) => void onMountCalls.push(run),
  // The original belongs to the runtime from before `resetModules`, where no
  // component is being rendered. The ladder cells only use this for editing.
  setContext: (_key: unknown, value: unknown) => value,
  getContext: () => undefined,
}));

const status = (over: Partial<AuditStatus> = {}): AuditStatus => ({
  path: "/data/audit_trail.jsonl",
  problem: null,
  checked: true,
  break_line: null,
  unsaved: 0,
  outage: 0,
  ...over,
});

const notSaving = (over: Partial<AuditStatus> = {}) =>
  status({
    problem: { type: "not_saving", cause: { type: "io", error: "No space left (os error 28)" } },
    unsaved: 1,
    outage: 1,
    ...over,
  });

const stores: Array<{ destroy: () => void }> = [];

/** The window after the store got `audit` from the backend. */
async function shell(audit: AuditStatus, engine?: Partial<SimStatus>) {
  // Imported after `resetModules`, so that renderer and view share one runtime.
  const { render } = await import("svelte/server");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { api } = await import("../../shared/ipc/api");
  const { default: App } = await import("../../app/App.svelte");
  stores.push(plc);
  vi.mocked(api.getAuditStatus).mockResolvedValue({ ok: true, data: audit });
  if (engine) plc.status = engine as SimStatus;

  plc.watchAudit();
  await new Promise((done) => setTimeout(done, 0));

  return render(App).body.replace(/<!--.*?-->/g, "");
}

/** The content of the live region that announces the audit warning. */
const liveRegion = (html: string) =>
  /<div class="audit-live" role="status">([\s\S]*?)<div class="editor-tabs/.exec(html)?.[1];

beforeEach(() => {
  onMountCalls.length = 0;
  vi.resetModules();
  vi.clearAllMocks();
});

afterEach(() => {
  for (const store of stores.splice(0)) store.destroy();
});

describe("the audit warning above the views", () => {
  it("stands below the FAULT banner and above the tabs", async () => {
    const html = await shell(notSaving(), {
      run_state: "fault",
      fault_code: 3,
      fault_message: "divide by zero",
    });

    const fault = html.indexOf('<p class="fault-banner" role="alert">FAULT 3');
    const warning = html.indexOf('class="audit-live" role="status"');
    const tabs = html.indexOf('class="editor-tabs');
    expect(fault).toBeGreaterThan(-1);
    expect(warning).toBeGreaterThan(fault);
    expect(tabs).toBeGreaterThan(warning);

    const region = liveRegion(html);
    expect(region).toContain("Audit log is not being saved.");
    expect(region).toContain("The app tries again with the next entry");
    expect(region).toContain("/data/audit_trail.jsonl");
    expect(region).toContain("No space left (os error 28)");
    // The count of waiting entries belongs to the Audit trail view.
    expect(region).not.toContain("Entries not saved yet");
  });

  it("is an empty live region while there is no problem", async () => {
    const html = await shell(status());

    expect(html).toContain('class="audit-live" role="status"');
    expect(liveRegion(html)?.replace(/<\/div>|\s/g, "")).toBe("");
    expect(html).not.toContain("Audit log");
  });

  it("writes a path with markup characters as text", async () => {
    const html = await shell(notSaving({ path: "/data/<b>&co/audit_trail.jsonl" }));

    expect(liveRegion(html)).toContain("/data/&lt;b>&amp;co/audit_trail.jsonl");
    expect(html).not.toContain("<b>");
  });
});

describe("the window at startup", () => {
  it("starts to ask about the audit log", async () => {
    const { render } = await import("svelte/server");
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { api } = await import("../../shared/ipc/api");
    const { default: App } = await import("../../app/App.svelte");
    stores.push(plc);
    vi.spyOn(plc, "init").mockResolvedValue();
    vi.mocked(api.getAuditStatus).mockResolvedValue({ ok: true, data: notSaving() });
    void render(App).body;
    expect(api.getAuditStatus).not.toHaveBeenCalled();

    // The first one is of App itself: its script runs before its children.
    onMountCalls[0]();
    await new Promise((done) => setTimeout(done, 0));

    expect(plc.init).toHaveBeenCalledTimes(1);
    expect(api.getAuditStatus).toHaveBeenCalledTimes(1);
    expect(plc.auditBanner?.title).toBe("Audit log is not being saved.");
  });
});

describe("Hide in the audit warning", () => {
  it("is a named button that empties the live region", async () => {
    const before = await shell(notSaving());
    const button = /<button[^>]*>\s*Hide\s*<\/button>/.exec(liveRegion(before) ?? "")?.[0];
    expect(button).toContain('type="button"');
    expect(button).toContain('aria-label="Hide audit log warning"');
    expect(button).toMatch(/class="[^"]*\btia-btn\b/);

    const { plc } = await import("../../shared/stores/plc.svelte");
    const { render } = await import("svelte/server");
    const { default: App } = await import("../../app/App.svelte");
    plc.hideAuditBanner();
    const after = render(App).body.replace(/<!--.*?-->/g, "");

    expect(after).toContain('class="audit-live" role="status"');
    expect(liveRegion(after)?.replace(/<\/div>|\s/g, "")).toBe("");
  });

  it("shows the break of the chain with the file and without an error line", async () => {
    const html = await shell(status({ break_line: 526 }));

    const region = liveRegion(html);
    expect(region).toContain("Audit log: the hash chain breaks at line 526.");
    expect(region).toContain("/data/audit_trail.jsonl");
    expect(region).not.toContain("Error:");
  });
});
