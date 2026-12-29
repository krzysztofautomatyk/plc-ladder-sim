/** The audit trail and the banners above the pages. */
import { api } from "../../ipc/api";
import { auditBannerNotice, auditExportText, auditProblemKeys } from "../../lib/auditText";
import type { AuditNotice } from "../../lib/auditText";
import type { AuditReport } from "../../types";
import { AUDIT_REFRESH_MS, faultText } from "./helpers";
import { Runtime } from "./runtime.svelte";

export class AuditWatch extends Runtime {
  /**
   * Asks about the audit log now and every second, in every engine state: a
   * failed write makes no event, and the check at start-up ends before the
   * window exists. Not part of `init()`, which the shell does not wait for.
   */
  watchAudit() {
    this.pollAuditStatus();
    const timer = setInterval(() => this.pollAuditStatus(), AUDIT_REFRESH_MS);
    this.unsubs.push(() => clearInterval(timer));
  }

  /** Skips its turn while a request is in flight. */
  protected pollAuditStatus() {
    if (!this.auditRequest) void this.askAuditStatus();
  }

  /**
   * Brings a state asked for after this call: a request already in flight may
   * have been answered before what the caller has just done.
   */
  async refreshAudit() {
    while (this.auditRequest) await this.auditRequest;
    await this.askAuditStatus();
  }

  /** Silent: a failed request keeps the last answer and writes no `message`. */
  protected askAuditStatus(): Promise<void> {
    const request = api
      .getAuditStatus()
      .then((res) => {
        if (res.ok && res.data) this.auditStatus = res.data;
        this.auditUnknown = !(res.ok && res.data);
      })
      .finally(() => {
        this.auditRequest = null;
      });
    this.auditRequest = request;
    return request;
  }

  /** Exports the report; the message comes from a state asked for afterwards. */
  async exportAudit(): Promise<{ report?: AuditReport; message: string }> {
    const res = await api.exportAudit();
    if (!res.ok || !res.data) return { message: auditExportText(res, null) };
    await this.refreshAudit();
    const status = this.auditUnknown ? null : this.auditStatus;
    return { report: res.data, message: auditExportText(res, status) };
  }

  /** Hides the warning until a kind of problem that is not hidden appears. */
  hideAuditBanner() {
    for (const key of auditProblemKeys(this.auditStatus)) this.hiddenAudit.add(key);
  }

  /** The audit log warning to keep on screen, else null. */
  get auditBanner(): AuditNotice | null {
    const keys = auditProblemKeys(this.auditStatus);
    if (keys.every((key) => this.hiddenAudit.has(key))) return null;
    return auditBannerNotice(this.auditStatus);
  }

  /** Currently selected network index, or -1. */
  /** The fault text to keep on screen while the engine is in FAULT, else null. */
  get faultBanner(): string | null {
    const s = this.status;
    return s?.run_state === "fault" ? faultText(s.fault_code, s.fault_message) : null;
  }
}
