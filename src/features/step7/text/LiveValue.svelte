<script lang="ts">
  /** What a variable of the code has in the simulated CPU just now. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { formats } from "../../../shared/stores/formats.svelte";
  import { within } from "../../sim7/live";
  import { s7 } from "../../sim7/s7.svelte";

  let { name }: { name: string } = $props();
  const full = $derived(within(name, s7.instance));
  $effect(() => s7.want([full]));
  const now = $derived(s7.value(full));
</script>

<code>{name}</code> = {#if now}<strong>{formats.show(now.value, now.type, full)}</strong> <small>{now.type}</small>{:else}<small>{t("nieznana")}</small>{/if}

<style>
  strong {
    color: var(--purple);
  }
  small {
    color: var(--text-muted);
  }
</style>
