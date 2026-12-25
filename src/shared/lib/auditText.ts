/**
 * Texts of the audit log warnings, one place for every view that shows them.
 * Pure: the state comes from `get_audit_status`, never from an error text,
 * which depends on the system and its language.
 */
import type {
  AuditProblem,
  AuditReport,
  AuditStatus,
  AuditWriteCause,
  CommandResult,
} from "./types";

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

const LOST_AT_CLOSE = "entries still unsaved when you close it are lost.";

const RETRY = `The app tries again with the next entry; ${LOST_AT_CLOSE}`;

const NOT_SAVING_BODY: Record<AuditWriteCause["type"], string> = {
  io: `${RETRY} Free disk space or allow writing to this file.`,
  missing: `The log file is missing, and the app does not start a new one while it is running. Put the file back, or restart the app to start a new log; ${LOST_AT_CLOSE}`,
  changed: `The log file was changed while the app was running, for example by a second copy of the app, so nothing is added to it. Put the original file back, or restart the app to continue the current file; ${LOST_AT_CLOSE}`,
};

/** A technical line, unless there is nothing to put in it. */
function detail(label: string, value: string | null): AuditNotice["details"] {
  return value ? [{ label, value }] : [];
}

/** Entries wait for the file: its folder or the write itself fails. */
function writeFails(problem: AuditProblem | null): boolean {
  return problem?.type === "folder" || problem?.type === "not_saving";
}

function problemNotice(problem: AuditProblem, path: string | null): AuditNotice {
  switch (problem.type) {
    case "no_folder":
      return {
        title: "Audit log: no data folder.",
        body: "This session's entries are not saved and are lost when you close the app. Check your user account, then restart the app.",
        details: detail("Error", problem.error),
      };
    case "folder":
      return {
        title: "Audit log: the data folder cannot be created.",
        body: `${RETRY} Check that you can write to this location.`,
        details: [...detail("Folder", problem.folder), ...detail("Error", problem.error)],
      };
    case "unreadable":
      return {
        title: "Audit log file cannot be read.",
        body: "Nothing is written to it, so this session's entries are lost when you close the app. Close the app, fix access to the file and start it again.",
        details: [...detail("File", path), ...detail("Error", problem.error)],
      };
    case "not_saving":
      return {
        title: "Audit log is not being saved.",
        body: NOT_SAVING_BODY[problem.cause.type],
        details: [
          ...detail("File", path),
          ...detail("Error", problem.cause.type === "io" ? problem.cause.error : null),
        ],
      };
  }
}

/** It says where the chain breaks and not why: the file cannot tell. */
function breakNotice(line: number, path: string | null): AuditNotice {
  return {
    title: `Audit log: the hash chain breaks at line ${line}.`,
    body: "New entries are still saved, but the file no longer passes the check. To start a new log, close the app and move the file.",
    details: detail("File", path),
  };
}

/** What there is to say about the log, the most urgent first. */
export function auditNotices(status: AuditStatus | null): AuditNotice[] {
  if (!status) return [];
  const notices: AuditNotice[] = [];
  if (status.problem) notices.push(problemNotice(status.problem, status.path));
  if (status.break_line !== null) notices.push(breakNotice(status.break_line, status.path));
  return notices;
}

/** The one text of the banner: a failing write also mentions the break. */
export function auditBannerNotice(status: AuditStatus | null): AuditNotice | null {
  const [first] = auditNotices(status);
  if (!first) return null;
  if (status && status.break_line !== null && writeFails(status.problem)) {
    const also = `The file also has a chain break at line ${status.break_line}.`;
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

export function auditBadges(_status: AuditStatus | null, _unknown: boolean): AuditBadge[] {
  return [];
}

export function auditExportText(
  _result: CommandResult<AuditReport>,
  _status: AuditStatus | null
): string {
  return "";
}

export function auditLoadErrorText(_error: string | null | undefined): string {
  return "";
}

export function auditCheckedText(_status: AuditStatus | null, _unknown: boolean): string | null {
  return null;
}
