<script lang="ts">
  import Button from "../../shared/components/Button.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { downloadText } from "../../shared/lib/downloadText";
  import { onMount } from "svelte";
  import { api } from "../../shared/ipc/api";
  import {
    auditBadges,
    auditCheckedText,
    auditLoadErrorText,
    auditNotices,
  } from "../../shared/lib/auditText";
  import type { AuditEntry } from "../../shared/types";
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
      await downloadText(`audit_report_${Date.now()}.json`, JSON.stringify(report, null, 2));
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
      <h1>{t("Audit trail")}</h1>
      <p>{t("Operator, system and Modbus client actions in a SHA-256 hash chain.")}</p>
    </div>
    <div class="tia-actions">
      <Button disabled={loading} onclick={refresh}>{t("Refresh")}</Button>
      <Button kind="primary" onclick={exportReport}
        >{t("Export report")}</Button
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
          <th>{t("Time")}</th>
          <th>{t("Actor")}</th>
          <th>{t("Action")}</th>
          <th>{t("Detail")}</th>
          <th>{t("Hash")}</th>
        </tr>
      </thead>
      <tbody>
        <!-- No key: the entries come from a file, where a copied line repeats its
             id, and Svelte throws on a repeated key. -->
        {#each entries as e}
          <tr>
            <td>{e.sequence}</td>
            <td style:font-family="var(--font-mono)" style:font-size="12px"
              >{new Date(e.timestamp).toLocaleString(localeTag())}</td
            >
            <td>{e.actor}</td>
            <td><strong style:color="var(--tia-blue)">{e.action}</strong></td>
            <td>{e.detail}</td>
            <td style:font-family="var(--font-mono)" style:font-size="12px" title={e.entry_hash}
              >{e.entry_hash.slice(0, 12)}…</td
            >
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>
