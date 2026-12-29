<script lang="ts">
  /** A value of a variable; a click on a whole number chooses decimal, hexadecimal or binary. */
  import { t } from "../i18n/index.svelte";
  import { hasFormats } from "../lib/valueFormat";
  import { formats } from "../stores/formats.svelte";

  let { value, type, name, block = "", label = name }: { value: string; type: string; name: string; /** Where a local variable belongs. */ block?: string; /** What the user calls it. */ label?: string } = $props();
  const ask = (e: MouseEvent) => formats.ask(e, value, type, name, block, label);
</script>

{#if hasFormats(type)}<button type="button" title={t("Kliknij, aby zmienić format: dziesiętnie, szesnastkowo, binarnie")} onclick={ask} oncontextmenu={ask}>{formats.show(value, type, name, block)}</button>{:else}{value}{/if}

<style>
  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  button:hover {
    text-decoration: underline;
  }
</style>
