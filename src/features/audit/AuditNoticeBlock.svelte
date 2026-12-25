<script lang="ts">
  /** One problem of the audit log, for the banner and the Audit trail view. */
  import type { Snippet } from "svelte";
  import type { AuditNotice } from "../../shared/lib/auditText";

  interface Props {
    notice: AuditNotice;
    /** Lines under the technical ones, for the view that has room for them. */
    lines?: string[];
    action?: Snippet;
  }
  let { notice, lines = [], action }: Props = $props();
</script>

<div class="audit-notice">
  <div class="audit-text">
    <p class="audit-title">{notice.title}</p>
    <p>{notice.body}</p>
    {#each notice.details as line (line.label)}
      <p>{line.label}: <span class="audit-value">{line.value}</span></p>
    {/each}
    {#each lines as line (line)}
      <p>{line}</p>
    {/each}
  </div>
  {@render action?.()}
</div>
