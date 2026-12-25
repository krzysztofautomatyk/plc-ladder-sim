import type { AuditStatus } from "./types";

export interface AuditNotice {
  title: string;
  body: string;
  details: { label: string; value: string }[];
}

export function auditNotices(_status: AuditStatus | null): AuditNotice[] {
  return [];
}
