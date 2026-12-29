/**
 * The Audit trail view says the same about the log file as the banner: badges in
 * the header and, below it, the checked file or one block for each problem.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AuditStatus } from "../../shared/types";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {},
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

const PATH = "/data/audit_trail.jsonl";

const status = (over: Partial<AuditStatus> = {}): AuditStatus => ({
  path: PATH,
  problem: null,
  checked: true,
  break_line: null,
  unsaved: 0,
  outage: 0,
  ...over,
});

const broken = status({ break_line: 526 });
const unreadable = status({ problem: { type: "unreadable", error: "Permission denied" } });
const notSavingAndBroken = status({
  problem: { type: "not_saving", cause: { type: "changed" } },
  break_line: 526,
  unsaved: 2,
  outage: 1,
});

const CHECKED = `File checked at startup: ${PATH}. The check finds entries changed or removed inside the file, not a rewritten file or a cut-off end.`;
const ABOUT_A_BREAK =
  "A break does not show who or what caused it. Older app versions started a new chain at every launch.";

const stores: Array<{ destroy: () => void }> = [];

/** The view while the store holds this state. */
async function panel(audit: AuditStatus | null, unknown = false) {
  // Imported after `resetModules`, so that renderer and view share one runtime.
  const { render } = await import("svelte/server");
  const { plc } = await import("../../shared/stores/plc.svelte");
  const { default: AuditPanel } = await import("./AuditPanel.svelte");
  stores.push(plc);
  plc.auditStatus = audit;
  plc.auditUnknown = unknown;
  const draw = () => render(AuditPanel).body.replace(/<!--.*?-->/g, "");
  return { plc, html: draw(), draw };
}

const badges = (html: string) =>
  [...html.matchAll(/<span class="(tia-badge[^"]*)">([^<]*)<\/span>/g)].map((m) => [
    m[2].trim(),
    m[1].trim(),
  ]);

/** Text of every paragraph, so that a line is compared as a whole. */
const paragraphs = (html: string) =>
  [...html.matchAll(/<p\b[^>]*>([\s\S]*?)<\/p>/g)].map((m) =>
    m[1].replace(/<[^>]+>/g, "").trim()
  );

const blocks = (html: string) => html.split('class="audit-notice"').length - 1;

beforeEach(() => {
  vi.resetModules();
});

afterEach(() => {
  for (const store of stores.splice(0)) store.destroy();
});

describe("the Audit trail view", () => {
  it("passes a checked file and names it", async () => {
    const { html } = await panel(status());

    expect(badges(html)).toEqual([["CHECK PASSED", "tia-badge run"]]);
    expect(paragraphs(html)).toContain("Operator, system and Modbus client actions in a SHA-256 hash chain.");
    expect(paragraphs(html)).toContain(CHECKED);
    expect(blocks(html)).toBe(0);
  });

  it("passes nothing when no file was there at startup", async () => {
    const { html } = await panel(status({ checked: false }));

    expect(badges(html)).toEqual([["NEW LOG", "tia-badge"]]);
    expect(paragraphs(html)).toContain(
      `No log file was found at startup, so this session started a new one: ${PATH}. The next start checks it.`
    );
    expect(html).not.toContain("File checked at startup");
    expect(blocks(html)).toBe(0);
  });

  it("names no file when there is none, as in the browser", async () => {
    const { html } = await panel(status({ path: null, checked: false }));

    expect(badges(html)).toEqual([]);
    expect(html).not.toContain("No log file was found");
    expect(html).not.toContain("File checked at startup");
  });

  it("describes a broken chain", async () => {
    const { html } = await panel(broken);

    expect(badges(html)).toEqual([["BREAK AT LINE 526", "tia-badge warn"]]);
    expect(blocks(html)).toBe(1);
    expect(paragraphs(html)).toContain("Audit log: the hash chain breaks at line 526.");
    expect(paragraphs(html)).toContain(`File: ${PATH}`);
    expect(paragraphs(html)).toContain(ABOUT_A_BREAK);
    expect(html).not.toContain("File checked at startup");
  });

  it("describes an unreadable file", async () => {
    const { html } = await panel(unreadable);

    expect(badges(html)).toEqual([["FILE NOT READ", "tia-badge warn"]]);
    expect(blocks(html)).toBe(1);
    expect(paragraphs(html)).toContain("Audit log file cannot be read.");
    expect(paragraphs(html)).toContain("Error: Permission denied");
    expect(html).not.toContain("Entries not saved yet");
    expect(html).not.toContain("File checked at startup");
  });

  it("gives a failed write and a break a block each, without Hide", async () => {
    const { html } = await panel(notSavingAndBroken);

    expect(badges(html)).toEqual([
      ["BREAK AT LINE 526", "tia-badge warn"],
      ["NOT SAVING", "tia-badge warn"],
    ]);
    expect(blocks(html)).toBe(2);
    expect(paragraphs(html)).toContain("Audit log is not being saved.");
    expect(paragraphs(html)).toContain("Entries not saved yet: 2.");
    expect(paragraphs(html)).toContain("Audit log: the hash chain breaks at line 526.");
    expect(paragraphs(html)).toContain(ABOUT_A_BREAK);
    expect(html).not.toContain("The file also has a chain break");
    expect(html).not.toMatch(/>\s*Hide\s*</);
  });

  it("keeps the last problem but passes nothing when the state is unknown", async () => {
    const { html } = await panel(broken, true);

    expect(badges(html)).toEqual([["STATE UNKNOWN", "tia-badge"]]);
    expect(blocks(html)).toBe(1);
  });

  it("does not call a file checked when the state is unknown", async () => {
    const { html } = await panel(status(), true);

    expect(badges(html)).toEqual([["STATE UNKNOWN", "tia-badge"]]);
    expect(html).not.toContain("File checked at startup");
  });

  it("claims nothing before the first answer", async () => {
    const { html } = await panel(null);

    expect(badges(html)).toEqual([]);
    expect(blocks(html)).toBe(0);
    expect(html).not.toContain("File checked at startup");
  });

  it("still describes the state after Hide", async () => {
    const { plc, draw } = await panel(broken);

    plc.hideAuditBanner();

    expect(plc.auditBanner).toBeNull();
    expect(paragraphs(draw())).toContain("Audit log: the hash chain breaks at line 526.");
  });

  it("lists who acted between the time and the action", async () => {
    const { html } = await panel(status());

    const headers = [...html.matchAll(/<th\b[^>]*>([^<]*)<\/th>/g)].map((m) => m[1].trim());
    expect(headers).toEqual(["#", "Time", "Actor", "Action", "Detail", "Hash"]);
  });
});
