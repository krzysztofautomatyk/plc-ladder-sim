/**
 * Texts of the audit log warnings, one place for every view that shows them.
 * Pure: the state comes from `get_audit_status`, never from an error text,
 * which depends on the system and its language.
 */
import type { AuditStatus, AuditWriteCause } from "./types";

export interface AuditNotice {
  title: string;
  body: string;
  /** Technical lines: the value may be a long path or a system error. */
  details: { label: string; value: string }[];
}

const LOST_AT_CLOSE = "entries still unsaved when you close it are lost.";

const NOT_SAVING_BODY: Record<AuditWriteCause["type"], string> = {
  io: `The app tries again with the next entry; ${LOST_AT_CLOSE} Free disk space or allow writing to this file.`,
  missing: `The log file is missing, and the app does not start a new one while it is running. Put the file back, or restart the app to start a new log; ${LOST_AT_CLOSE}`,
  changed: `The log file was changed while the app was running, for example by a second copy of the app, so nothing is added to it. Put the original file back, or restart the app to continue the current file; ${LOST_AT_CLOSE}`,
};

/** What there is to say about the log, the most urgent first. */
export function auditNotices(status: AuditStatus | null): AuditNotice[] {
  const problem = status?.problem;
  if (problem?.type !== "not_saving") return [];

  const details: AuditNotice["details"] = [];
  if (status?.path) details.push({ label: "File", value: status.path });
  if (problem.cause.type === "io" && problem.cause.error) {
    details.push({ label: "Error", value: problem.cause.error });
  }
  return [
    {
      title: "Audit log is not being saved.",
      body: NOT_SAVING_BODY[problem.cause.type],
      details,
    },
  ];
}

export function auditBannerNotice(_status: AuditStatus | null): AuditNotice | null {
  return null;
}

export function auditProblemKeys(_status: AuditStatus | null): string[] {
  return [];
}
