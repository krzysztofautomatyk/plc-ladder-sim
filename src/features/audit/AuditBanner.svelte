<script lang="ts">
  /** Warning that the audit log does not do its job, above every view. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import AuditNoticeBlock from "./AuditNoticeBlock.svelte";

  /** Gives the focus a place to go: the button that had it disappears. */
  let { onHide }: { onHide: () => void } = $props();

  const notice = $derived(plc.auditBanner);

  function hide() {
    plc.hideAuditBanner();
    onHide();
  }
</script>

<!-- The container is always there, so that what appears in it is announced. -->
<div class="audit-live" role="status">
  {#if notice}
    <AuditNoticeBlock {notice}>
      {#snippet action()}
        <Button
          class="audit-hide"
          aria-label={t("Hide audit log warning")}
          onclick={hide}>{t("Hide")}</Button
        >
      {/snippet}
    </AuditNoticeBlock>
  {/if}
</div>
