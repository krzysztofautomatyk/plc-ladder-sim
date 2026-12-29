/**
 * The window asks about the audit log on its own clock: a failed write makes no
 * event, and the check at start-up ends before the window exists.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AuditReport, AuditStatus, CommandResult, SimStatus } from "../types";

// The events of the backend come from the same stand-in.
vi.mock("../ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../ipc/api")),
}));
vi.mock("../ipc/api", () => ({
  api: { getAuditStatus: vi.fn(), exportAudit: vi.fn() },
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

type Answer = CommandResult<AuditStatus>;

const status = (over: Partial<AuditStatus> = {}): AuditStatus => ({
  path: "/data/audit_trail.jsonl",
  problem: null,
  checked: true,
  break_line: null,
  unsaved: 0,
  outage: 0,
  ...over,
});

const failing = status({
  problem: { type: "not_saving", cause: { type: "missing" } },
  unsaved: 1,
  outage: 1,
});

const answer = (data: AuditStatus): Answer => ({ ok: true, data });

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

const openStores: Array<() => void> = [];

/** A store on a fake clock, switched on after the imports. It is not asking yet. */
async function freshStore() {
  const { plc } = await import("./plc.svelte");
  const { api } = await import("../ipc/api");
  vi.useFakeTimers();
  openStores.push(() => plc.destroy());
  const ask = vi.mocked(api.getAuditStatus);
  ask.mockResolvedValue(answer(status()));
  return { plc, ask, exporting: vi.mocked(api.exportAudit) };
}

const settle = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.resetModules();
  vi.resetAllMocks();
});

afterEach(() => {
  for (const close of openStores.splice(0)) close();
  vi.useRealTimers();
});

describe("watchAudit", () => {
  it("asks at once and then every second, also in RUN", async () => {
    const { plc, ask } = await freshStore();
    plc.status = { running: true, run_state: "run" } as SimStatus;
    expect(plc.auditStatus).toBeNull();

    plc.watchAudit();

    expect(ask).toHaveBeenCalledTimes(1);
    await settle();
    expect(plc.auditStatus).toEqual(status());

    ask.mockResolvedValue(answer(failing));
    await vi.advanceTimersByTimeAsync(999);
    expect(ask).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1);

    expect(ask).toHaveBeenCalledTimes(2);
    expect(plc.auditStatus).toEqual(failing);
    expect(plc.auditBanner?.title).toBe("Audit log is not being saved.");
  });

  it("keeps one request in flight", async () => {
    const { plc, ask } = await freshStore();
    const first = deferred<Answer>();
    ask.mockReturnValueOnce(first.promise);

    plc.watchAudit();
    await vi.advanceTimersByTimeAsync(5000);

    expect(ask).toHaveBeenCalledTimes(1);
    first.resolve(answer(failing));
    await settle();
    expect(plc.auditStatus).toEqual(failing);
    await vi.advanceTimersByTimeAsync(1000);
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("stops asking after destroy", async () => {
    const { plc, ask } = await freshStore();
    plc.watchAudit();
    await settle();

    plc.destroy();
    await vi.advanceTimersByTimeAsync(5000);

    expect(ask).toHaveBeenCalledTimes(1);
  });

  it("keeps the last state when a request fails and writes no message", async () => {
    const { plc, ask } = await freshStore();
    ask.mockResolvedValueOnce(answer(failing));
    plc.message = "Simulation RUN";
    plc.watchAudit();
    await settle();
    ask.mockResolvedValue({ ok: false, error: "IPC gone" });

    await vi.advanceTimersByTimeAsync(2000);

    expect(ask).toHaveBeenCalledTimes(3);
    expect(plc.auditStatus).toEqual(failing);
    expect(plc.message).toBe("Simulation RUN");
  });
});

describe("hiding the banner", () => {
  const BROKEN = "Audit log: the hash chain breaks at line 526.";
  const NOT_SAVING = "Audit log is not being saved.";

  const broken = status({ break_line: 526 });
  const write = (outage: number, error = "disk full", over: Partial<AuditStatus> = {}) =>
    status({
      problem: { type: "not_saving", cause: { type: "io", error } },
      unsaved: 1,
      outage,
      ...over,
    });

  it("hides what is shown until a kind that is not hidden appears", async () => {
    const { plc } = await freshStore();
    plc.auditStatus = broken;
    expect(plc.auditBanner?.title).toBe(BROKEN);

    plc.hideAuditBanner();
    expect(plc.auditBanner).toBeNull();

    plc.auditStatus = write(1, "disk full", { break_line: 526 });
    expect(plc.auditBanner?.title).toBe(NOT_SAVING);
    expect(plc.auditBanner?.body).toContain("The file also has a chain break at line 526.");

    plc.auditStatus = status({ break_line: 526, outage: 1 });
    expect(plc.auditBanner).toBeNull();
  });

  it("keeps a failed write hidden while it is the same failure", async () => {
    const { plc } = await freshStore();
    plc.auditStatus = status({
      problem: { type: "folder", folder: "/data", error: "Not a directory" },
      unsaved: 1,
      outage: 1,
    });
    plc.hideAuditBanner();

    plc.auditStatus = write(1, "another error");

    expect(plc.auditBanner).toBeNull();
  });

  it("shows a new failure even when the window saw no recovery", async () => {
    const { plc } = await freshStore();
    plc.auditStatus = write(1);
    plc.hideAuditBanner();

    plc.auditStatus = write(2);

    expect(plc.auditBanner?.title).toBe(NOT_SAVING);
  });

  it("hides both problems at once", async () => {
    const { plc } = await freshStore();
    plc.auditStatus = write(1, "disk full", { break_line: 526 });

    plc.hideAuditBanner();

    expect(plc.auditBanner).toBeNull();
    plc.auditStatus = status({ break_line: 526, outage: 1 });
    expect(plc.auditBanner).toBeNull();
    plc.auditStatus = write(1);
    expect(plc.auditBanner).toBeNull();
  });

  it("is forgotten with the window", async () => {
    const { plc } = await freshStore();
    plc.auditStatus = broken;
    plc.hideAuditBanner();
    vi.resetModules();

    const { plc: next } = await freshStore();
    next.auditStatus = broken;

    expect(next.auditBanner?.title).toBe(BROKEN);
  });
});

const report: AuditReport = {
  generated_at: "2026-12-25T00:00:00Z",
  entry_count: 7,
  chain_valid: true,
  head_hash: "abc",
  entries: [],
};

describe("refreshAudit", () => {
  it("waits for the request in flight and then sends its own", async () => {
    const { plc, ask } = await freshStore();
    const old = deferred<Answer>();
    const own = deferred<Answer>();
    ask.mockReturnValueOnce(old.promise).mockReturnValueOnce(own.promise);
    plc.watchAudit();
    let done = false;

    void plc.refreshAudit().then(() => (done = true));
    await vi.advanceTimersByTimeAsync(3000);
    expect(ask).toHaveBeenCalledTimes(1);

    old.resolve(answer(status()));
    await settle();
    expect(ask).toHaveBeenCalledTimes(2);
    expect(done).toBe(false);

    await vi.advanceTimersByTimeAsync(3000);
    expect(ask).toHaveBeenCalledTimes(2);
    own.resolve(answer(failing));
    await settle();

    expect(done).toBe(true);
    expect(plc.auditStatus).toEqual(failing);
  });

  it("keeps one request at a time for two callers", async () => {
    const { plc, ask } = await freshStore();
    const first = deferred<Answer>();
    const second = deferred<Answer>();
    ask.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);

    void plc.refreshAudit();
    void plc.refreshAudit();
    await settle();
    expect(ask).toHaveBeenCalledTimes(1);

    first.resolve(answer(status()));
    await settle();
    expect(ask).toHaveBeenCalledTimes(2);
    second.resolve(answer(failing));
    await settle();
    expect(plc.auditStatus).toEqual(failing);
  });

  it("marks the state unknown after a failed request and keeps the banner", async () => {
    const { plc, ask } = await freshStore();
    ask.mockResolvedValueOnce(answer(failing));
    await plc.refreshAudit();
    expect(plc.auditUnknown).toBe(false);
    ask.mockResolvedValueOnce({ ok: false, error: "IPC gone" });

    await plc.refreshAudit();

    expect(plc.auditUnknown).toBe(true);
    expect(plc.auditBanner?.title).toBe("Audit log is not being saved.");

    await plc.refreshAudit();

    expect(plc.auditUnknown).toBe(false);
    expect(plc.auditBanner).toBeNull();
  });
});

describe("exportAudit", () => {
  it("takes the message from a state asked for after the export", async () => {
    const { plc, ask, exporting } = await freshStore();
    plc.auditStatus = status();
    const stale = deferred<Answer>();
    ask.mockReturnValueOnce(stale.promise);
    ask.mockResolvedValue(answer(status({ break_line: 526 })));
    exporting.mockResolvedValue({ ok: true, data: report });
    plc.watchAudit();

    const exported = plc.exportAudit();
    await settle();
    stale.resolve(answer(status()));

    expect(await exported).toEqual({
      report,
      message: "Report exported. Entries: 7. Chain check failed at line 526 of the log file.",
    });
    expect(exporting.mock.invocationCallOrder[0]).toBeLessThan(ask.mock.invocationCallOrder[1]);
  });

  it("does not pass the check when the state cannot be asked for", async () => {
    const { plc, ask, exporting } = await freshStore();
    plc.auditStatus = status();
    ask.mockResolvedValue({ ok: false, error: "IPC gone" });
    exporting.mockResolvedValue({ ok: true, data: report });

    expect((await plc.exportAudit()).message).toBe(
      "Report exported. Entries: 7. Log file state unknown."
    );
  });

  it("returns only a message when the export fails", async () => {
    const { plc, ask, exporting } = await freshStore();
    exporting.mockResolvedValue({ ok: false, error: "IPC gone" });

    expect(await plc.exportAudit()).toEqual({
      message: "Report not exported. Press Export report again. (IPC gone)",
    });
    expect(ask).not.toHaveBeenCalled();
  });
});
