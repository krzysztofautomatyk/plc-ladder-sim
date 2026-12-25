<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../../shared/lib/api";
  import {
    auditBadges,
    auditCheckedText,
    auditLoadErrorText,
    auditNotices,
  } from "../../shared/lib/auditText";
  import type { AuditEntry } from "../../shared/lib/types";
  import { plc } from "../../shared/stores/plc.svelte";
  import AuditNoticeBlock from "./AuditNoticeBlock.svelte";

  let entries = $state<AuditEntry[]>([]);
  let loading = $state(false);
  let message = $state("");
  let loadError = $state("");

  // The state of the log file comes from the store, as for the banner; hiding
  // the banner changes nothing here.
  const badges = $derived(auditBadges(plc.auditStatus, plc.auditUnknown));
  const notices = $derived(auditNotices(plc.auditStatus));
  const checked = $derived(auditCheckedText(plc.auditStatus, plc.auditUnknown));

  async function loadEntries() {
    loading = true;
    const list = await api.getAudit(100);
    loading = false;
    // Only a failed request is an error: the browser mock answers without data.
    loadError = list.ok ? "" : auditLoadErrorText(list.error);
    if (list.ok && list.data) entries = list.data.reverse();
  }

  function refresh() {
    void loadEntries();
    void plc.refreshAudit();
  }

  async function exportReport() {
    const { report, message: text } = await plc.exportAudit();
    if (report) {
      const blob = new Blob([JSON.stringify(report, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `audit_report_${Date.now()}.json`;
      a.click();
      URL.revokeObjectURL(url);
    }
    message = text;
    if (report) await loadEntries();
  }

  onMount(() => {
    void loadEntries();
    // The state is asked for by the store already; only the entries are not.
    const t = setInterval(loadEntries, 5000);
    return () => clearInterval(t);
  });
</script>

<!-- One root, so that the view scrolls as a whole and no part of it is cut. -->
<div class="audit-view">
  <div class="tia-page-header">
    <div>
      <h1>Audit trail</h1>
      <p>Operator, system and Modbus client actions in a SHA-256 hash chain.</p>
    </div>
    <div class="tia-actions">
      <button type="button" class="tia-btn" disabled={loading} onclick={refresh}>Refresh</button>
      <button type="button" class="tia-btn tia-btn-primary" onclick={exportReport}
        >Export report</button
      >
      {#each badges as badge (badge.text)}
        <span class={["tia-badge", badge.kind]}>{badge.text}</span>
      {/each}
    </div>
  </div>
  {#if checked}
    <p class="audit-line">{checked}</p>
  {/if}
  {#each notices as notice (notice.title)}
    <AuditNoticeBlock {notice} lines={notice.viewLines} />
  {/each}
  <div role="status">
    {#if message}
      <p class="audit-line">{message}</p>
    {/if}
  </div>
  {#if loadError}
    <p class="audit-line">{loadError}</p>
  {/if}
  <div class="tia-table-wrap">
    <table class="tia-table">
      <thead>
        <tr>
          <th>#</th>
          <th>Time</th>
          <th>Actor</th>
          <th>Action</th>
          <th>Detail</th>
          <th>Hash</th>
        </tr>
      </thead>
      <tbody>
        <!-- No key: the entries come from a file, where a copied line repeats its
             id, and Svelte throws on a repeated key. -->
        {#each entries as e}
          <tr>
            <td>{e.sequence}</td>
            <td style="font-family:var(--font-mono);font-size:11px"
              >{new Date(e.timestamp).toLocaleString()}</td
            >
            <td>{e.actor}</td>
            <td><strong style="color:var(--tia-blue)">{e.action}</strong></td>
            <td>{e.detail}</td>
            <td style="font-family:var(--font-mono);font-size:10px" title={e.entry_hash}
              >{e.entry_hash.slice(0, 12)}…</td
            >
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>
