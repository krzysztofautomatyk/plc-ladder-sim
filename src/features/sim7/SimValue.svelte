<script lang="ts">
  /** The value of a variable in the simulated CPU: click a bit to turn it, anything else to type. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { formats } from "../../shared/stores/formats.svelte";
  import { hasFormats } from "../../shared/lib/valueFormat";
  import { mirror } from "../mirror/mirror.svelte";
  import { s7 } from "./s7.svelte";
  import { setOnce, valueMenu } from "./valueMenu.svelte";

  let { name }: { name: string } = $props();
  const now = $derived(s7.value(name));
  const shown = $derived(now ? formats.show(now.value, now.type, name) : "");
  const many = $derived(!!now && hasFormats(now.type));
  const bit = $derived(now?.type === "Bool");
  const on = $derived(now?.value === "TRUE");
  const asked = $derived({ name, full: true, uses: () => mirror.select(name, true) });
  let typing = $state<string | null>(null);

  async function done() {
    const text = typing;
    typing = null;
    if (text !== null && text.trim() && now && text !== shown) await setOnce(name, formats.read(text, now.type, name));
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
      <button type="button" class="bit" class:on aria-pressed={on} title={t("{0}: kliknij, aby przełączyć. Zmienną, którą zapisuje program, kliknięcie wymusza. Prawy przycisk: więcej", name)} aria-label={`${name}: ${now.value}`} onclick={(e) => void valueMenu.act(e, asked)} oncontextmenu={(e) => void valueMenu.open(e, asked)}>{now.value}</button>
    {:else if typing !== null}
      <!-- svelte-ignore a11y_autofocus -->
      <input autofocus size={Math.max(12, typing.length)} aria-label={t("Nowa wartość {0}", name)} bind:value={typing} onkeydown={key} onblur={() => void done()} />
    {:else}
      <button type="button" class="number" title={t("{0} ({1}): kliknij, aby zmienić", name, now.type)} onclick={() => (typing = shown)} oncontextmenu={(e) => void valueMenu.open(e, asked)}>{shown}</button>
      {#if many}<button type="button" class="format" title={t("Format wartości: dziesiętnie, szesnastkowo, binarnie")} aria-label={t("Format wartości {0}", name)} onclick={(e) => formats.ask(e, now.value, now.type, name)}>{(formats.of(name) ?? "auto").toUpperCase()}</button>{/if}
    {/if}
    <button
      type="button"
      class="hold"
      aria-pressed={now.forced}
      title={now.forced ? t("Wymuszona: kliknij, aby zwolnić") : t("Wymuś tę wartość: wraca na początku i na końcu każdego cyklu, ale w trakcie cyklu program może ją zmienić")}
      aria-label={now.forced ? t("Zwolnij {0}", name) : t("Wymuś {0}", name)}
      onclick={() => void s7.force(name, now.forced ? null : now.value)}><Icon name="lock" size={12} /></button
    >
  </span>
{/if}

<style>
  .value {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    font-family: var(--font-mono);
    font-size: 14px;
    white-space: nowrap;
  }
  button {
    padding: 1px 7px;
    border: 1px solid var(--border);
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
    font-weight: 600;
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
    opacity: 0.5;
  }
  .format {
    padding: 1px 4px;
    border-color: transparent;
    background: none;
    color: var(--text-muted);
    font-size: 12px;
  }
  .format:hover {
    border-color: var(--accent);
    color: var(--text);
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
    padding: 1px 6px;
    font: inherit;
  }
</style>
