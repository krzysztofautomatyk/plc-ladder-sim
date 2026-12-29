<script lang="ts">
  /** Diagnostics: Logs and Audit trail accessible independently of the tree. */
  import Tabs from "../../shared/components/Tabs.svelte";
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import LogsView from "./LogsView.svelte";
  import AuditPanel from "../audit/AuditPanel.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";

  let tab = $state<"logs" | "audit">("logs");
</script>

<div class="diag-view">
  <div class="diag-head">
    <Tabs
      tabs={[{ id: "logs", label: t("Logs"), icon: "terminal" }, { id: "audit", label: t("Audit trail"), icon: "activity" }]}
      value={tab}
      label={t("Diagnostics sections")}
      onselect={(id) => (tab = id)}
    />
    <span class="diag-note">
      <Icon name="info" size={16} /> {t("Independent diagnostics — not part of the PLC project tree")}
    </span>
    <Button onclick={() => plc.setView("ladder")}>
      <Icon name="chevron-left" size={16} /> {t("Back to editor")}
    </Button>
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
  .diag-note {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: 1;
    min-width: 0;
    font-size: 12px;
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
