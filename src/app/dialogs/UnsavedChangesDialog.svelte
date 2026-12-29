<script lang="ts">
  /** Asks before unsaved edits are thrown away. */
  import { t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import ConfirmDialog from "../../shared/components/ConfirmDialog.svelte";

  let { labels, onAnswer }: { labels: string[]; onAnswer: (discard: boolean) => void } = $props();

  // Nobody may be left waiting. After an answer this does nothing.
  onMount(() => () => onAnswer(false));
</script>

<ConfirmDialog
  title={t("Odrzucić niezapisane zmiany?")}
  text={t("Te zmiany zostaną utracone:")}
  items={labels}
  cancelLabel={t("Wróć do edycji")}
  confirmLabel={t("Odrzuć zmiany")}
  danger
  {onAnswer}
/>
