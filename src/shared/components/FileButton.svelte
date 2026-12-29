<script lang="ts">
  /** A button that asks for a file. A real button, so that the keyboard reaches it too. */
  import type { Snippet } from "svelte";
  import Button from "./Button.svelte";

  interface Props {
    accept: string;
    onchange: (e: Event & { currentTarget: HTMLInputElement }) => unknown;
    title?: string;
    children: Snippet;
  }
  let { accept, onchange, title, children }: Props = $props();
  let input = $state<HTMLInputElement>();
</script>

<Button {title} onclick={() => input?.click()}>{@render children()}</Button>
<input bind:this={input} type="file" {accept} {onchange} hidden />
