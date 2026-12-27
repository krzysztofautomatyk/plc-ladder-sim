<script lang="ts">
  /** Shows what `dialogs` asks. Mounted once, last in the window. */
  import { dialogs } from "../stores/dialogs.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import PromptDialog from "./PromptDialog.svelte";
</script>

{#if dialogs.current}
  {#key dialogs.current}
    {#if dialogs.current.kind === "confirm"}
      <ConfirmDialog {...dialogs.current.ask} onAnswer={(yes) => dialogs.reply(yes)} />
    {:else}
      <PromptDialog {...dialogs.current.ask} onAnswer={(text) => dialogs.reply(text)} />
    {/if}
  {/key}
{/if}
