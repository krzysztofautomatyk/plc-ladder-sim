<script lang="ts">
  /** The windows of the larger commands; `ladder.dialog` says which one is open. */
  import { ladder } from "../lib/ladderEditing.svelte";
  import CopiesDialog from "./CopiesDialog.svelte";
  import ReplaceAddressDialog from "./ReplaceAddressDialog.svelte";
  import TemplatesDialog from "./TemplatesDialog.svelte";

  const onClose = () => (ladder.dialog = null);
</script>

{#if ladder.dialog === "replace"}
  <ReplaceAddressDialog {onClose} />
{:else if ladder.dialog === "copies"}
  <CopiesDialog {onClose} />
{:else if ladder.dialog === "templates"}
  <TemplatesDialog {onClose} />
{/if}
