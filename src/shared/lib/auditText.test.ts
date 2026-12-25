import { describe, expect, it } from "vitest";
import { auditNotices } from "./auditText";
import type { AuditStatus, AuditWriteCause } from "./types";

const PATH = "/data/audit_trail.jsonl";

const status = (over: Partial<AuditStatus> = {}): AuditStatus => ({
  path: PATH,
  problem: null,
  break_line: null,
  unsaved: 0,
  outage: 0,
  ...over,
});

const notSaving = (cause: AuditWriteCause) =>
  status({ problem: { type: "not_saving", cause }, unsaved: 1, outage: 1 });

const TITLE = "Audit log is not being saved.";
const FILE = { label: "File", value: PATH };

describe("auditNotices", () => {
  it("says nothing before the first answer", () => {
    expect(auditNotices(null)).toEqual([]);
  });

  it("says nothing about a log without a problem", () => {
    expect(auditNotices(status())).toEqual([]);
  });

  it.each([
    {
      label: "a system error",
      cause: { type: "io", error: "Permission denied (os error 13)" } as const,
      body: "The app tries again with the next entry; entries still unsaved when you close it are lost. Free disk space or allow writing to this file.",
      details: [FILE, { label: "Error", value: "Permission denied (os error 13)" }],
    },
    {
      label: "a system error without a text",
      cause: { type: "io", error: "" } as const,
      body: "The app tries again with the next entry; entries still unsaved when you close it are lost. Free disk space or allow writing to this file.",
      details: [FILE],
    },
    {
      label: "a missing file",
      cause: { type: "missing" } as const,
      body: "The log file is missing, and the app does not start a new one while it is running. Put the file back, or restart the app to start a new log; entries still unsaved when you close it are lost.",
      details: [FILE],
    },
    {
      label: "a changed file",
      cause: { type: "changed" } as const,
      body: "The log file was changed while the app was running, for example by a second copy of the app, so nothing is added to it. Put the original file back, or restart the app to continue the current file; entries still unsaved when you close it are lost.",
      details: [FILE],
    },
  ])("explains $label", ({ cause, body, details }) => {
    expect(auditNotices(notSaving(cause))).toEqual([{ title: TITLE, body, details }]);
  });
});
