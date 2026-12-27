<script lang="ts">
  /** Asks before unsaved edits are thrown away. */
  import { onMount } from "svelte";
  import ConfirmDialog from "../shared/components/ConfirmDialog.svelte";

  let { labels, onAnswer }: { labels: string[]; onAnswer: (discard: boolean) => void } = $props();

  // Nobody may be left waiting. After an answer this does nothing.
  onMount(() => () => onAnswer(false));
</script>

<ConfirmDialog
  title="Odrzucić niezapisane zmiany?"
  text="Te zmiany zostaną utracone:"
  items={labels}
  cancelLabel="Wróć do edycji"
  confirmLabel="Odrzuć zmiany"
  danger
  {onAnswer}
/>
