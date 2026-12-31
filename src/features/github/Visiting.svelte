<script lang="ts">
  /** Says that an older version is open, and has the way back. */
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import type { GithubVersion } from "../../shared/types/github";
  import { github } from "./github.svelte";

  let { version }: { version: GithubVersion } = $props();
  const busy = $derived(!!github.busy);
</script>

<div class="visiting" role="status">
  <p>
    <strong>{t("Otwarta jest starsza wersja: „{0}”", version.title)}</strong>
    <small>{version.author} · {new Date(version.at).toLocaleString(localeTag())} · <span class="mono">{version.id.slice(0, 7)}</span></small>
  </p>
  <p>
    {#if github.link?.edited}{t("Ma Twoje zmiany. Przy powrocie do najnowszej wersji zostaną jako osobny projekt na liście. Możesz też zapisać całość jako nową wersję.")}
    {:else}{t("Historia się nie zmieniła. Wróć do najnowszej wersji albo zapisz tę jako nową, jeśli ma zostać.")}{/if}
  </p>
  <div class="row">
    <Button kind="primary" disabled={busy} onclick={() => void github.goToNewest()}><Icon name="undo" size={16} /> {t("Wróć do najnowszej wersji")}</Button>
    <Button disabled={busy || !github.account} onclick={() => void github.saveVersion("", false)}><Icon name="save" size={16} /> {t("Zapisz jako nową wersję")}</Button>
  </div>
</div>

<style>
  .visiting {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-left: 4px solid var(--amber);
    background: var(--amber-soft);
  }
  p {
    margin: 0;
  }
  small {
    display: block;
    font-size: 12px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
