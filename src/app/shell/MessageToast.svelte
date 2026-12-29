<script lang="ts">
  /** The last message above the status bar. A problem stays until somebody closes it, the rest goes by itself. */
  import Icon from "../../shared/components/Icon.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { messages } from "../../shared/stores/messages.svelte";

  const SHOWN_MS = 8_000;
  let held = $state(false);
  const message = $derived(messages.shown);

  $effect(() => {
    if (!message || message.problem || held) return;
    const timer = setTimeout(() => messages.shown === message && messages.tell("", false), SHOWN_MS);
    return () => clearTimeout(timer);
  });
</script>

<!-- Both stand here for good: a reader tells only what changes in a region that it already knows. -->
<div class="told" role="status">{message && !message.problem ? message.text : ""}</div>
<div class="told" role="alert">{message?.problem ? message.text : ""}</div>

{#if message && !messages.open}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="toast-message"
    class:problem={message.problem}
    onpointerenter={() => (held = true)}
    onpointerleave={() => (held = false)}
    onfocusin={() => (held = true)}
    onfocusout={() => (held = false)}
  >
    <span class="sign" aria-hidden="true"><Icon name={message.problem ? "warning" : "info"} size={16} /></span>
    <span class="toast-text">{message.text}</span>
    <button type="button" title={t("Dismiss message")} aria-label={t("Dismiss message")} onclick={() => messages.tell("", false)}>
      <Icon name="x" size={16} />
    </button>
  </div>
{/if}

<style>
  .told {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .sign {
    display: inline-flex;
    flex-shrink: 0;
    padding-top: 2px;
    color: var(--cds-support-info);
  }
  .problem .sign {
    color: var(--red-text);
  }
</style>
