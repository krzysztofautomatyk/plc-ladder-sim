<script lang="ts">
  /** The value of a variable in the simulated CPU: click a bit to turn it, anything else to type. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { s7 } from "./s7.svelte";

  let { name }: { name: string } = $props();
  const now = $derived(s7.value(name));
  const bit = $derived(now?.type === "Bool");
  const on = $derived(now?.value === "TRUE");
  let typing = $state<string | null>(null);

  async function done() {
    const text = typing;
    typing = null;
    if (text !== null && text.trim() && text !== now?.value) await s7.write(name, text);
  }
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") void done();
    else if (e.key === "Escape") typing = null;
  }
</script>

{#if now}
  <span class="value" class:forced={now.forced}>
    {#if bit}
      <button type="button" class="bit" class:on aria-pressed={on} title={t("{0}: kliknij, aby przełączyć", name)} onclick={() => void s7.write(name, on ? "FALSE" : "TRUE")}>{now.value}</button>
    {:else if typing !== null}
      <!-- svelte-ignore a11y_autofocus -->
      <input autofocus aria-label={t("Nowa wartość {0}", name)} bind:value={typing} onkeydown={key} onblur={() => void done()} />
    {:else}
      <button type="button" class="number" title={t("{0} ({1}): kliknij, aby zmienić", name, now.type)} onclick={() => (typing = now.value)}>{now.value}</button>
    {/if}
    <button
      type="button"
      class="hold"
      aria-pressed={now.forced}
      title={now.forced ? t("Wymuszona: kliknij, aby zwolnić") : t("Wymuś tę wartość: wraca na początku i na końcu każdego cyklu, ale w trakcie cyklu program może ją zmienić")}
      aria-label={now.forced ? t("Zwolnij {0}", name) : t("Wymuś {0}", name)}
      onclick={() => void s7.force(name, now.forced ? null : now.value)}><Icon name="lock" size={11} /></button
    >
  </span>
{/if}

<style>
  .value {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    font-family: var(--font-mono);
    font-size: 11.5px;
    white-space: nowrap;
  }
  button {
    padding: 1px 7px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--bg-card);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  .bit {
    min-width: 50px;
    color: var(--text-muted);
  }
  .bit.on {
    border-color: var(--green);
    background: var(--green-soft);
    color: var(--green-text);
    font-weight: 700;
  }
  .number:hover,
  .bit:hover {
    border-color: var(--accent);
  }
  .hold {
    display: inline-flex;
    padding: 2px;
    border-color: transparent;
    background: none;
    color: var(--text-muted);
    opacity: 0;
  }
  .value:hover .hold,
  .hold:focus-visible,
  .forced .hold {
    opacity: 1;
  }
  .forced .hold {
    border-color: var(--amber);
    background: var(--amber-soft);
    color: var(--amber-text);
  }
  input {
    width: 130px;
    padding: 1px 6px;
    font: inherit;
  }
</style>
