import { describe, expect, it } from "vitest";
import { auditBannerNotice, auditNotices, auditProblemKeys } from "./auditText";
import type { AuditProblem, AuditStatus, AuditWriteCause } from "./types";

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

const FOLDER = "/data";
const DENIED = "Permission denied (os error 13)";
const ERROR = { label: "Error", value: DENIED };

const problemStatus = (problem: AuditProblem, over: Partial<AuditStatus> = {}) =>
  status({ problem, ...over });

const unreadable = (error: string) => problemStatus({ type: "unreadable", error });
const folderBlocked = (error: string, over: Partial<AuditStatus> = {}) =>
  problemStatus({ type: "folder", folder: FOLDER, error }, { unsaved: 1, outage: 1, ...over });
const noFolder = (error: string) =>
  problemStatus({ type: "no_folder", error }, { path: null, unsaved: 1 });

const UNREADABLE = {
  title: "Audit log file cannot be read.",
  body: "Nothing is written to it, so this session's entries are lost when you close the app. Close the app, fix access to the file and start it again.",
};
const BREAK = {
  title: "Audit log: the hash chain breaks at line 526.",
  body: "New entries are still saved, but the file no longer passes the check. To start a new log, close the app and move the file.",
  details: [FILE],
};
const FOLDER_BLOCKED = {
  title: "Audit log: the data folder cannot be created.",
  body: "The app tries again with the next entry; entries still unsaved when you close it are lost. Check that you can write to this location.",
};
const NO_FOLDER = {
  title: "Audit log: no data folder.",
  body: "This session's entries are not saved and are lost when you close the app. Check your user account, then restart the app.",
};
const ALSO_BROKEN = "The file also has a chain break at line 526.";

describe("auditNotices for the other states", () => {
  it.each([
    {
      label: "a file that cannot be read",
      state: unreadable(DENIED),
      notice: { ...UNREADABLE, details: [FILE, ERROR] },
    },
    {
      label: "an unreadable file without an error text",
      state: unreadable(""),
      notice: { ...UNREADABLE, details: [FILE] },
    },
    { label: "a break of the chain", state: status({ break_line: 526 }), notice: BREAK },
    {
      label: "a data folder that cannot be created",
      state: folderBlocked(DENIED),
      notice: { ...FOLDER_BLOCKED, details: [{ label: "Folder", value: FOLDER }, ERROR] },
    },
    {
      label: "a blocked folder without an error text",
      state: folderBlocked(""),
      notice: { ...FOLDER_BLOCKED, details: [{ label: "Folder", value: FOLDER }] },
    },
    {
      label: "no data folder",
      state: noFolder("unknown path"),
      notice: { ...NO_FOLDER, details: [{ label: "Error", value: "unknown path" }] },
    },
    {
      label: "no data folder and no error text",
      state: noFolder(""),
      notice: { ...NO_FOLDER, details: [] },
    },
  ])("explains $label", ({ state, notice }) => {
    expect(auditNotices(state)).toEqual([notice]);
    expect(auditBannerNotice(state)).toEqual(notice);
  });

  it("blames nobody for a break", () => {
    const [notice] = auditNotices(status({ break_line: 3 }));
    const text = JSON.stringify(notice);

    expect(text).toContain("line 3");
    for (const word of ["tampered", "modified", "corrupted", "evidence", "attack"]) {
      expect(text.toLowerCase()).not.toContain(word);
    }
  });

  it.each([
    { label: "a failed write", state: { ...notSaving({ type: "missing" }), break_line: 526 } },
    { label: "a blocked folder", state: folderBlocked(DENIED, { break_line: 526 }) },
  ])("keeps $label and the break apart, the write first", ({ state }) => {
    const [writing, broken, ...rest] = auditNotices(state);

    expect(rest).toEqual([]);
    expect(broken).toEqual(BREAK);
    expect(writing.body).not.toContain("chain break");
    expect(auditBannerNotice(state)).toEqual({
      ...writing,
      body: `${writing.body} ${ALSO_BROKEN}`,
    });
  });

  it("has nothing for the banner without a problem", () => {
    expect(auditBannerNotice(null)).toBeNull();
    expect(auditBannerNotice(status())).toBeNull();
  });
});

describe("auditProblemKeys", () => {
  it.each([
    { label: "before the first answer", state: null, keys: [] },
    { label: "without a problem", state: status(), keys: [] },
    { label: "for no data folder", state: noFolder("x"), keys: ["no_folder"] },
    { label: "for an unreadable file", state: unreadable("x"), keys: ["unreadable"] },
    { label: "for a break", state: status({ break_line: 1 }), keys: ["chain"] },
    { label: "for a blocked folder", state: folderBlocked("x"), keys: ["write:1"] },
    {
      label: "for a failed write",
      state: { ...notSaving({ type: "changed" }), outage: 2 },
      keys: ["write:2"],
    },
    {
      label: "for a failed write and a break",
      state: { ...notSaving({ type: "missing" }), break_line: 1 },
      keys: ["write:1", "chain"],
    },
  ])("names the kinds $label", ({ state, keys }) => {
    expect(auditProblemKeys(state)).toEqual(keys);
  });
});
