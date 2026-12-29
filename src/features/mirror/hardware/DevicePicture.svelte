<script lang="ts">
  /** The front of a device from the symbols that `PictureDefs` has put into the page. */
  import { mirror } from "../mirror.svelte";
  import { pictures } from "./pictures.svelte";

  let { model, x = 0, y = 0, size = 44 }: { model: string; x?: number; y?: number; size?: number } = $props();
  const picture = $derived(pictures.of(model));
</script>

{#if picture && mirror.index}
  <svg {x} {y} width={size} height={size} viewBox="0 0 {picture.width} {picture.height}" aria-hidden="true">
    <use href="#{picture.id}" />
  </svg>
{/if}
