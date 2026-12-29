<script lang="ts">
  /**
   * Asks before File → Zakończ closes the application. Unsaved edits are named,
   * so that nobody loses them without knowing.
   */
  import { t } from "../../shared/i18n/index.svelte";
  import ConfirmDialog from "../../shared/components/ConfirmDialog.svelte";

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
  title={t("Zakończyć aplikację?")}
  text={unsaved
    ? t("Masz niezapisane zmiany, które zostaną utracone:")
    : t("Czy na pewno zakończyć PLC Ladder Simulator Pro?")}
  items={labels}
  confirmLabel={unsaved ? t("Zakończ bez zapisywania") : t("Zakończ")}
  danger={unsaved}
  onAnswer={(yes) => (yes ? onConfirm() : onCancel())}
/>
