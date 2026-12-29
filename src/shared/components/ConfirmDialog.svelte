<script lang="ts" module>
  export interface ConfirmRequest {
    title: string;
    text: string;
    /** What it is about, e.g. the edits that would be lost. */
    items?: string[];
    confirmLabel: string;
    cancelLabel?: string;
    /** The answer loses something. */
    danger?: boolean;
  }
</script>

<script lang="ts">
  /** A question with two answers. The safe one has the focus. */
  import { t } from "../i18n/index.svelte";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    text,
    items = [],
    confirmLabel,
    cancelLabel = t("Anuluj"),
    danger = false,
    onAnswer,
  }: ConfirmRequest & { onAnswer: (yes: boolean) => void } = $props();
</script>

<Dialog {title} alert width={430} onClose={() => onAnswer(false)}>
  <p>{text}</p>
  {#if items.length}
    <ul>
      {#each items as item (item)}
        <li>{item}</li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <button type="button" class="tia-btn" data-autofocus onclick={() => onAnswer(false)}
      >{cancelLabel}</button
    >
    <button
      type="button"
      class="tia-btn tia-btn-primary"
      class:danger
      onclick={() => onAnswer(true)}>{confirmLabel}</button
    >
  {/snippet}
</Dialog>

<style>
  ul {
    margin: -6px 0 0;
    padding-left: 20px;
  }
  .danger {
    background: var(--red);
    border-color: var(--red);
    color: #fff;
  }
</style>
