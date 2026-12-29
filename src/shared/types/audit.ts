/** The audit trail. */

export interface AuditEntry {
  id: string;
  sequence: number;
  timestamp: string;
  actor: string;
  action: string;
  detail: string;
  program_hash: string;
  prev_hash: string;
  entry_hash: string;
}

export interface AuditReport {
  generated_at: string;
  entry_count: number;
  chain_valid: boolean;
  head_hash: string;
  entries: AuditEntry[];
}

/** Why an entry could not be written to the log file. */
export type AuditWriteCause =
  | { type: "io"; error: string }
  | { type: "missing" }
  | { type: "changed" };

export type AuditProblem =
  | { type: "no_folder"; error: string }
  | { type: "folder"; folder: string; error: string }
  | { type: "unreadable"; error: string }
  | { type: "not_saving"; cause: AuditWriteCause };

/** State of the audit log file, as `get_audit_status` reports it. */
export interface AuditStatus {
  path: string | null;
  problem: AuditProblem | null;
  /** A file was there at startup and was read; a log just started is not checked. */
  checked: boolean;
  /** First break of the chain, as a line number of the file. */
  break_line: number | null;
  /** Entries held in memory that are not in the file. */
  unsaved: number;
  /** Raised each time writing starts to fail. */
  outage: number;
}
