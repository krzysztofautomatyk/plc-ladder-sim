/**
 * Texts of the audit log warnings, one place for every view that shows them.
 * Pure: the state comes from `get_audit_status`, never from an error text,
 * which depends on the system and its language.
 */
import { perLanguage, t } from "../i18n/index.svelte";
import type {
  AuditProblem,
  AuditReport,
  AuditStatus,
  AuditWriteCause,
  CommandResult,
} from "../types";

export interface AuditBadge {
  text: string;
  /** Class of `.tia-badge`, if it has one. */
  kind: "run" | "warn" | null;
}

export interface AuditNotice {
  title: string;
  body: string;
  /** Lines of the Audit trail view only; the banner leaves them out. */
  viewLines?: string[];
  /** Technical lines: the value may be a long path or a system error. */
  details: { label: string; value: string }[];
}

const LOST_AT_CLOSE = perLanguage(() => t("entries still unsaved when you close it are lost."));

const RETRY = perLanguage(() => t("The app tries again with the next entry; {0}", LOST_AT_CLOSE()));

const NOT_SAVING_BODY = perLanguage((): Record<AuditWriteCause["type"], string> => ({
  io: t("{0} Free disk space or allow writing to this file.", RETRY()),
  missing: t("The log file is missing, and the app does not start a new one while it is running. Put the file back, or restart the app to start a new log; {0}", LOST_AT_CLOSE()),
  changed: t("The log file was changed while the app was running, for example by a second copy of the app, so nothing is added to it. Put the original file back, or restart the app to continue the current file; {0}", LOST_AT_CLOSE()),
}));

/** A technical line, unless there is nothing to put in it. */
function detail(label: string, value: string | null): AuditNotice["details"] {
  return value ? [{ label, value }] : [];
}

/** Entries wait for the file: its folder or the write itself fails. */
function writeFails(problem: AuditProblem | null): boolean {
  return problem?.type === "folder" || problem?.type === "not_saving";
}

/** For the view: how many entries the file does not have. */
function waitingLines(unsaved: number): string[] {
  return [t("Entries not saved yet: {0}.", unsaved)];
}

function problemNotice(problem: AuditProblem, status: AuditStatus): AuditNotice {
  const { path, unsaved } = status;
  switch (problem.type) {
    case "no_folder":
      return {
        title: t("Audit log: no data folder."),
        body: t("This session's entries are not saved and are lost when you close the app. Check your user account, then restart the app."),
        details: detail(t("Error"), problem.error),
      };
    case "folder":
      return {
        title: t("Audit log: the data folder cannot be created."),
        body: t("{0} Check that you can write to this location.", RETRY()),
        details: [...detail("Folder", problem.folder), ...detail(t("Error"), problem.error)],
        viewLines: waitingLines(unsaved),
      };
    case "unreadable":
      return {
        title: t("Audit log file cannot be read."),
        body: t("Nothing is written to it, so this session's entries are lost when you close the app. Close the app, fix access to the file and start it again."),
        details: [...detail(t("File"), path), ...detail(t("Error"), problem.error)],
      };
    case "not_saving":
      return {
        title: t("Audit log is not being saved."),
        body: NOT_SAVING_BODY()[problem.cause.type],
        details: [
          ...detail(t("File"), path),
          ...detail(t("Error"), problem.cause.type === "io" ? problem.cause.error : null),
        ],
        viewLines: waitingLines(unsaved),
      };
  }
}

/** It says where the chain breaks and not why: the file cannot tell. */
function breakNotice(line: number, path: string | null, saving: boolean): AuditNotice {
  const result = saving
    ? t("New entries are still saved, but the file no longer passes the check.")
    : t("The file did not pass the check at startup.");
  return {
    title: t("Audit log: the hash chain breaks at line {0}.", line),
    body: t("{0} To start a new log, close the app and move the file.", result),
    details: detail(t("File"), path),
    viewLines: [
      t("A break does not show who or what caused it. Older app versions started a new chain at every launch."),
    ],
  };
}

/** What there is to say about the log, the most urgent first. */
export function auditNotices(status: AuditStatus | null): AuditNotice[] {
  if (!status) return [];
  const notices: AuditNotice[] = [];
  if (status.problem) notices.push(problemNotice(status.problem, status));
  if (status.break_line !== null) {
    notices.push(breakNotice(status.break_line, status.path, !status.problem));
  }
  return notices;
}

/** The one text of the banner: a failing write also mentions the break. */
export function auditBannerNotice(status: AuditStatus | null): AuditNotice | null {
  const [first] = auditNotices(status);
  if (!first) return null;
  if (status && status.break_line !== null && writeFails(status.problem)) {
    const also = t("The file also has a chain break at line {0}.", status.break_line);
    return { ...first, body: `${first.body} ${also}` };
  }
  return first;
}

/**
 * The kinds of problems of this state, for what Hide leaves hidden. A failure
 * of writing carries its number, so that the next one is a new kind.
 */
export function auditProblemKeys(status: AuditStatus | null): string[] {
  if (!status) return [];
  const keys: string[] = [];
  const problem = status.problem;
  if (problem) keys.push(writeFails(problem) ? `write:${status.outage}` : problem.type);
  if (status.break_line !== null) keys.push("chain");
  return keys;
}

/**
 * Badges of the Audit trail view. A passed check is claimed for a file that was
 * read at startup, without a problem and without a break, and for nothing else.
 */
export function auditBadges(status: AuditStatus | null, unknown: boolean): AuditBadge[] {
  if (unknown) return [{ text: t("STATE UNKNOWN"), kind: null }];
  if (!status) return [];
  const { problem, break_line } = status;
  if (!problem && break_line === null) {
    if (status.checked) return [{ text: t("CHECK PASSED"), kind: "run" }];
    // Without a path there is no log at all: the browser mode.
    return status.path ? [{ text: t("NEW LOG"), kind: null }] : [];
  }

  const badges: AuditBadge[] = [];
  if (break_line !== null) badges.push({ text: t("BREAK AT LINE {0}", break_line), kind: "warn" });
  if (problem) {
    const text = problem.type === "unreadable" ? t("FILE NOT READ") : t("NOT SAVING");
    badges.push({ text, kind: "warn" });
  }
  return badges;
}

/** The system's error, after the text that says what to do. */
function errorDetail(error: string | null | undefined): string {
  return error ? ` (${error})` : "";
}

/** Set when the file is no longer the one this session left. */
function goneText(problem: AuditProblem | null): string | null {
  if (problem?.type !== "not_saving") return null;
  switch (problem.cause.type) {
    case "missing":
      return t("The log file is missing now, so it is not checked.");
    case "changed":
      return t("The log file was changed while the app was running, so its current content is not checked.");
    case "io":
      return null;
  }
}

/** The check was made at startup; it says nothing about a file that is gone. */
function exportCheckText({ problem, break_line: line, checked }: AuditStatus): string {
  const noFile = t("No log file was found at startup to check.");
  const gone = goneText(problem);
  if (gone && line !== null) {
    return t("At startup the chain check failed at line {0} of the log file. {1}", line, gone);
  }
  if (gone) return checked ? gone : `${noFile} ${gone}`;
  if (line !== null) return t("Chain check failed at line {0} of the log file.", line);
  return checked ? t("Chain check passed.") : noFile;
}

/** What an export says; `status` is `null` when the state of the file is unknown. */
export function auditExportText(
  result: CommandResult<AuditReport>,
  status: AuditStatus | null
): string {
  if (!result.ok || !result.data) {
    return t("Report not exported. Press Export report again.{0}", errorDetail(result.error));
  }
  const exported = t("Report exported. Entries: {0}", result.data.entry_count);
  const unknown = t("{0}. Log file state unknown.", exported);
  if (!status) return unknown;

  const { problem, break_line: line, unsaved } = status;
  if (problem?.type === "unreadable") {
    return t("{0}, this session only. The log file could not be read.", exported);
  }
  if (problem?.type === "no_folder") {
    return t("{0}, this session only. They are not saved to a log file.", exported);
  }
  // A report that fails beside a state without a break cannot be explained.
  if (line === null && !result.data.chain_valid) return unknown;

  const waiting = writeFails(problem) ? t(" Entries not saved to the log file: {0}.", unsaved) : "";
  return `${exported}. ${exportCheckText(status)}${waiting}`;
}

export function auditLoadErrorText(error: string | null | undefined): string {
  return t("Audit entries not loaded. Press Refresh.{0}", errorDetail(error));
}

/** The line about a file without a problem, or about a log just started. */
export function auditCheckedText(status: AuditStatus | null, unknown: boolean): string | null {
  if (unknown || !status?.path || status.problem || status.break_line !== null) return null;
  if (!status.checked) {
    return t("No log file was found at startup, so this session started a new one: {0}. The next start checks it.", status.path);
  }
  return t("File checked at startup: {0}. The check finds entries changed or removed inside the file, not a rewritten file or a cut-off end.", status.path);
}
