import { describe, expect, it } from "vitest";
import {
  auditBadges,
  auditBannerNotice,
  auditCheckedText,
  auditExportText,
  auditLoadErrorText,
  auditNotices,
  auditProblemKeys,
} from "./auditText";
import type {
  AuditProblem,
  AuditReport,
  AuditStatus,
  AuditWriteCause,
  CommandResult,
} from "../types";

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

const notSaving = (cause: AuditWriteCause) =>
  status({ problem: { type: "not_saving", cause }, unsaved: 1, outage: 1 });

const TITLE = "Audit log is not being saved.";
const FILE = { label: "File", value: PATH };
/** Lines of the Audit trail view only, from "Dodatkowa linia" of the UI spec. */
const ONE_WAITING = ["Entries not saved yet: 1."];
const ABOUT_A_BREAK = [
  "A break does not show who or what caused it. Older app versions started a new chain at every launch.",
];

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
    expect(auditNotices(notSaving(cause))).toEqual([
      { title: TITLE, body, details, viewLines: ONE_WAITING },
    ]);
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
  viewLines: ABOUT_A_BREAK,
};
/** Beside a write that fails: nothing may say that entries are saved. */
const BREAK_NOT_SAVING = {
  ...BREAK,
  body: "The file did not pass the check at startup. To start a new log, close the app and move the file.",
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
      notice: {
        ...FOLDER_BLOCKED,
        details: [{ label: "Folder", value: FOLDER }, ERROR],
        viewLines: ONE_WAITING,
      },
    },
    {
      label: "a blocked folder without an error text",
      state: folderBlocked(""),
      notice: {
        ...FOLDER_BLOCKED,
        details: [{ label: "Folder", value: FOLDER }],
        viewLines: ONE_WAITING,
      },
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
    expect(broken).toEqual(BREAK_NOT_SAVING);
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

describe("the lines of the view", () => {
  it("counts every entry that waits", () => {
    const [notice] = auditNotices({ ...notSaving({ type: "missing" }), unsaved: 12 });

    expect(notice.viewLines).toEqual(["Entries not saved yet: 12."]);
  });

  it.each([
    { label: "an unreadable file", state: unreadable(DENIED) },
    { label: "no data folder", state: noFolder("x") },
  ])("has none for $label", ({ state }) => {
    expect(auditNotices(state)[0].viewLines ?? []).toEqual([]);
  });
});

const BADGE_BREAK = { text: "BREAK AT LINE 526", kind: "warn" };
const BADGE_NOT_SAVING = { text: "NOT SAVING", kind: "warn" };

describe("auditBadges", () => {
  it.each([
    {
      label: "without a problem",
      state: status(),
      badges: [{ text: "CHECK PASSED", kind: "run" }],
    },
    {
      label: "for a new log",
      state: status({ checked: false }),
      badges: [{ text: "NEW LOG", kind: null }],
    },
    {
      label: "for a new log that fails",
      state: { ...notSaving({ type: "missing" }), checked: false },
      badges: [BADGE_NOT_SAVING],
    },
    {
      label: "without a file, as in the browser",
      state: status({ path: null, checked: false }),
      badges: [],
    },
    { label: "for a break", state: status({ break_line: 526 }), badges: [BADGE_BREAK] },
    {
      label: "for an unreadable file",
      state: unreadable(DENIED),
      badges: [{ text: "FILE NOT READ", kind: "warn" }],
    },
    {
      label: "for a failed write",
      state: notSaving({ type: "changed" }),
      badges: [BADGE_NOT_SAVING],
    },
    { label: "for a blocked folder", state: folderBlocked(DENIED), badges: [BADGE_NOT_SAVING] },
    { label: "for no data folder", state: noFolder("x"), badges: [BADGE_NOT_SAVING] },
    {
      label: "for a failed write and a break",
      state: { ...notSaving({ type: "missing" }), break_line: 526 },
      badges: [BADGE_BREAK, BADGE_NOT_SAVING],
    },
    { label: "before the first answer", state: null, badges: [] },
  ])("shows what it knows $label", ({ state, badges }) => {
    expect(auditBadges(state, false)).toEqual(badges);
  });

  it.each([
    { label: "a clean state", state: status() },
    { label: "a break", state: status({ break_line: 526 }) },
    { label: "no state at all", state: null },
  ])("says only that the state is unknown after $label", ({ state }) => {
    expect(auditBadges(state, true)).toEqual([{ text: "STATE UNKNOWN", kind: null }]);
  });
});

const report = (chain_valid: boolean): CommandResult<AuditReport> => ({
  ok: true,
  data: { generated_at: "", entry_count: 7, chain_valid, head_hash: "", entries: [] },
});

const waiting = (over: Partial<AuditStatus> = {}) => ({
  ...notSaving({ type: "io", error: DENIED }),
  unsaved: 3,
  ...over,
});

/** The file is no longer the one this session left. */
const gone = (type: "missing" | "changed", over: Partial<AuditStatus> = {}) => ({
  ...notSaving({ type }),
  unsaved: 3,
  ...over,
});

const UNKNOWN_EXPORT = "Report exported. Entries: 7. Log file state unknown.";

describe("auditExportText", () => {
  it.each([
    {
      label: "without a problem",
      state: status(),
      valid: true,
      text: "Report exported. Entries: 7. Chain check passed.",
    },
    {
      label: "with entries that wait",
      state: waiting(),
      valid: true,
      text: "Report exported. Entries: 7. Chain check passed. Entries not saved to the log file: 3.",
    },
    {
      label: "for a new log",
      state: status({ checked: false }),
      valid: true,
      text: "Report exported. Entries: 7. No log file was found at startup to check.",
    },
    {
      label: "with a blocked folder",
      state: folderBlocked(DENIED, { unsaved: 3, checked: false }),
      valid: true,
      text: "Report exported. Entries: 7. No log file was found at startup to check. Entries not saved to the log file: 3.",
    },
    {
      label: "for a broken chain",
      state: status({ break_line: 526 }),
      valid: false,
      text: "Report exported. Entries: 7. Chain check failed at line 526 of the log file.",
    },
    {
      label: "for a broken chain with entries that wait",
      state: waiting({ break_line: 526 }),
      valid: false,
      text: "Report exported. Entries: 7. Chain check failed at line 526 of the log file. Entries not saved to the log file: 3.",
    },
    {
      label: "for a missing file",
      state: gone("missing"),
      valid: true,
      text: "Report exported. Entries: 7. The log file is missing now, so it is not checked. Entries not saved to the log file: 3.",
    },
    {
      label: "for a changed file",
      state: gone("changed"),
      valid: true,
      text: "Report exported. Entries: 7. The log file was changed while the app was running, so its current content is not checked. Entries not saved to the log file: 3.",
    },
    {
      label: "for a missing file that was new",
      state: gone("missing", { checked: false }),
      valid: true,
      text: "Report exported. Entries: 7. No log file was found at startup to check. The log file is missing now, so it is not checked. Entries not saved to the log file: 3.",
    },
    {
      label: "for a missing file with a broken chain",
      state: gone("missing", { break_line: 526 }),
      valid: false,
      text: "Report exported. Entries: 7. At startup the chain check failed at line 526 of the log file. The log file is missing now, so it is not checked. Entries not saved to the log file: 3.",
    },
    {
      label: "for a changed file with a broken chain",
      state: gone("changed", { break_line: 526 }),
      valid: false,
      text: "Report exported. Entries: 7. At startup the chain check failed at line 526 of the log file. The log file was changed while the app was running, so its current content is not checked. Entries not saved to the log file: 3.",
    },
    {
      label: "for an unreadable file",
      state: unreadable(DENIED),
      valid: false,
      text: "Report exported. Entries: 7, this session only. The log file could not be read.",
    },
    {
      label: "without a data folder",
      state: noFolder("x"),
      valid: true,
      text: "Report exported. Entries: 7, this session only. They are not saved to a log file.",
    },
    { label: "when the state is unknown", state: null, valid: true, text: UNKNOWN_EXPORT },
  ])("reports the export $label", ({ state, valid, text }) => {
    expect(auditExportText(report(valid), state)).toBe(text);
  });

  it.each([
    { label: "a clean state", state: status() },
    { label: "entries that wait", state: waiting() },
    { label: "a new log", state: status({ checked: false }) },
    { label: "a missing file", state: gone("missing") },
  ])("claims no passed check for a failed report beside $label", ({ state }) => {
    expect(auditExportText(report(false), state)).toBe(UNKNOWN_EXPORT);
  });

  it("says what to do when the export fails", () => {
    expect(auditExportText({ ok: false, error: "IPC gone" }, status())).toBe(
      "Report not exported. Press Export report again. (IPC gone)"
    );
  });
});

describe("auditLoadErrorText", () => {
  it("says what to do when the entries do not load", () => {
    expect(auditLoadErrorText("IPC gone")).toBe(
      "Audit entries not loaded. Press Refresh. (IPC gone)"
    );
  });
});

describe("auditCheckedText", () => {
  it("names the file and the limits of the check", () => {
    expect(auditCheckedText(status(), false)).toBe(
      "File checked at startup: /data/audit_trail.jsonl. The check finds entries changed or removed inside the file, not a rewritten file or a cut-off end."
    );
  });

  it("does not call a new log checked", () => {
    expect(auditCheckedText(status({ checked: false }), false)).toBe(
      "No log file was found at startup, so this session started a new one: /data/audit_trail.jsonl. The next start checks it."
    );
  });

  it.each([
    { label: "before the first answer", state: null, unknown: false },
    { label: "when the state is unknown", state: status(), unknown: true },
    { label: "without a file", state: status({ path: null }), unknown: false },
    { label: "with a break", state: status({ break_line: 1 }), unknown: false },
    { label: "with a problem", state: unreadable("x"), unknown: false },
  ])("says nothing $label", ({ state, unknown }) => {
    expect(auditCheckedText(state, unknown)).toBeNull();
  });
});
