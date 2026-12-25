/**
 * The window asks about the audit log on its own clock: a failed write makes no
 * event, and the check at start-up ends before the window exists.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AuditStatus, CommandResult, SimStatus } from "../lib/types";

vi.mock("../lib/api", () => ({
  api: { getAuditStatus: vi.fn() },
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

type Answer = CommandResult<AuditStatus>;

const status = (over: Partial<AuditStatus> = {}): AuditStatus => ({
  path: "/data/audit_trail.jsonl",
  problem: null,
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
  const { api } = await import("../lib/api");
  vi.useFakeTimers();
  openStores.push(() => plc.destroy());
  const ask = vi.mocked(api.getAuditStatus);
  ask.mockResolvedValue(answer(status()));
  return { plc, ask };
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
