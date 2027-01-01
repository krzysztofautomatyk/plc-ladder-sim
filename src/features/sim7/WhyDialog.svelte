<script lang="ts">
  /** Where the value of a variable comes from: every place that sets it, its condition and what is missing for it now. */
  import Button from "../../shared/components/Button.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { s7 } from "./s7.svelte";
  import Trace from "./Trace.svelte";
  import { why } from "./why.svelte";

  const asked = $derived(why.asked!);
  $effect(() => s7.want([asked.name]));
  const now = $derived(s7.value(asked.name)?.value ?? asked.value);
  const forced = $derived(s7.forceOf(asked.name));
</script>

<Dialog title={t("Skąd wartość {0}?", asked.name)} width={760} onClose={why.close}>
  {#if forced}
    <p class="held">{t("Zmienna jest wymuszona na {0}, więc program nie ma na nią wpływu.", forced.value)}</p>
    <Button onclick={() => void s7.force(forced.name, null)}>{t("Zwolnij wymuszenie")}</Button>
  {/if}
  <div class="trace"><Trace missing={[{ ...asked, value: now }]} neutral unfold onleave={why.close} /></div>
</Dialog>

<style>
  .held {
    padding: 8px 12px;
    background: var(--amber-soft);
    color: var(--amber-text);
  }
  .trace {
    max-height: 60vh;
    overflow: auto;
  }
</style>
