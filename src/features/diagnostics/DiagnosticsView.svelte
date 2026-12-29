<script lang="ts">
  /** Diagnostics: Logs and Audit trail accessible independently of the tree. */
  import { t } from "../../shared/i18n/index.svelte";
  import LogsView from "./LogsView.svelte";
  import AuditPanel from "../audit/AuditPanel.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";

  let tab = $state<"logs" | "audit">("logs");
</script>

<div class="diag-view">
  <div class="diag-head">
    <div class="diag-tabs" role="tablist" aria-label={t("Diagnostics sections")}>
      <button
        type="button"
        role="tab"
        aria-selected={tab === "logs"}
        class:active={tab === "logs"}
        onclick={() => (tab = "logs")}
      >
        <Icon name="terminal" size={14} /> {t("Logs")}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === "audit"}
        class:active={tab === "audit"}
        onclick={() => (tab = "audit")}
      >
        <Icon name="activity" size={14} /> {t("Audit trail")}
      </button>
    </div>
    <span class="diag-note">
      <Icon name="info" size={13} /> {t("Independent diagnostics — not part of the PLC project tree")}
    </span>
    <button type="button" class="tia-btn" onclick={() => plc.setView("ladder")}>
      <Icon name="chevron-left" size={14} /> {t("Back to editor")}
    </button>
  </div>
  <div class="diag-body">
    {#if tab === "logs"}
      <LogsView />
    {:else}
      <AuditPanel />
    {/if}
  </div>
</div>

<style>
  .diag-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-editor);
  }
  .diag-head {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 14px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }
  .diag-tabs {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-card);
  }
  .diag-tabs button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 11.5px;
    font-weight: 600;
  }
  .diag-tabs button:hover {
    color: var(--text-strong);
    background: var(--bg-hover);
  }
  .diag-tabs button.active {
    background: var(--accent);
    color: #fff;
  }
  .diag-note {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: 1;
    min-width: 0;
    font-size: 11px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .diag-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .diag-body > :global(*) {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
</style>
