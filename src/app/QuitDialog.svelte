<script lang="ts">
  /**
   * Asks before File → Zakończ closes the application. Unsaved edits are named,
   * so that nobody loses them without knowing.
   */
  import ConfirmDialog from "../shared/components/ConfirmDialog.svelte";

  let {
    labels = [],
    onCancel,
    onConfirm,
  }: {
    labels?: string[];
    onCancel: () => void;
    onConfirm: () => void;
  } = $props();

  const unsaved = $derived(labels.length > 0);
</script>

<ConfirmDialog
  title="Zakończyć aplikację?"
  text={unsaved
    ? "Masz niezapisane zmiany, które zostaną utracone:"
    : "Czy na pewno zakończyć PLC Ladder Simulator Pro?"}
  items={labels}
  confirmLabel={unsaved ? "Zakończ bez zapisywania" : "Zakończ"}
  danger={unsaved}
  onAnswer={(yes) => (yes ? onConfirm() : onCancel())}
/>
