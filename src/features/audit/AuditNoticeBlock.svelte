<script lang="ts">
  /** One problem of the audit log, for the banner and the Audit trail view. */
  import type { Snippet } from "svelte";
  import type { AuditNotice } from "../../shared/lib/auditText";

  let { notice, action }: { notice: AuditNotice; action?: Snippet } = $props();
</script>

<div class="audit-notice">
  <div class="audit-text">
    <p class="audit-title">{notice.title}</p>
    <p>{notice.body}</p>
    {#each notice.details as line (line.label)}
      <p>{line.label}: <span class="audit-value">{line.value}</span></p>
    {/each}
  </div>
  {@render action?.()}
</div>
