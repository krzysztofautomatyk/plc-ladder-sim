<script lang="ts">
  /** Warning that the audit log does not do its job, above every view. */
  import { plc } from "../../shared/stores/plc.svelte";

  const notice = $derived(plc.auditBanner);
</script>

<!-- The container is always there, so that what appears in it is announced. -->
<div class="audit-live" role="status">
  {#if notice}
    <div class="audit-notice">
      <p class="audit-title">{notice.title}</p>
      <p>{notice.body}</p>
      {#each notice.details as line (line.label)}
        <p>{line.label}: <span class="audit-value">{line.value}</span></p>
      {/each}
    </div>
  {/if}
</div>
