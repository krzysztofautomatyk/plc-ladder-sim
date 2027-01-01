<script lang="ts">
  /** What a change does to a block, before it is made. */
  import Button from "../../../shared/components/Button.svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { mirror } from "../../mirror/mirror.svelte";
  import { review } from "../../step7/session/review.svelte";
  import BlockCompare from "./BlockCompare.svelte";
  import { countOf, diffBlock } from "./blocks";

  const asked = $derived(review.asked!.review);
  let everything = $state(false);
  const block = $derived.by(() => {
    const { name, before, after } = asked;
    return before || after ? diffBlock({ kind: before && after ? "changed" : before ? "removed" : "added", name, before, after }, (text) => mirror.tr(text)) : null;
  });
  const same = $derived(!block || (!countOf(block) && !block.notes.length));
</script>

<Dialog title={asked.title} width={1100} onClose={() => review.reply(false)}>
  {#if asked.text}<p>{asked.text}</p>{/if}
  {#if same}<p>{t("Obie wersje są takie same.")}</p>
  {:else}
    <label><input type="checkbox" bind:checked={everything} /> {t("Pokaż też sieci bez zmian")}</label>
    <div class="view"><BlockCompare block={block!} {everything} /></div>
  {/if}
  {#snippet footer()}
    <Button data-autofocus onclick={() => review.reply(false)}>{asked.confirm ? t("Anuluj") : t("Zamknij")}</Button>
    {#if asked.confirm}<Button kind={asked.confirm.danger ? "danger" : "primary"} onclick={() => review.reply(true)}>{asked.confirm.label}</Button>{/if}
  {/snippet}
</Dialog>

<style>
  .view {
    max-height: 60vh;
    margin-top: 8px;
    overflow: auto;
    border: 1px solid var(--border);
  }
</style>
