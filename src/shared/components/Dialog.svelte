<script lang="ts" module>
  /** Open dialogs, the topmost last: only that one answers to keys. */
  const open: symbol[] = [];
</script>

<script lang="ts">
  /**
   * The one modal window of the application: look, focus and keys.
   * Escape and × close it, Enter submits it when it has `onSubmit`, Tab stays
   * inside, and the focus goes back to where it was.
   */
  import { t } from "../i18n/index.svelte";
  import { onMount, tick, type Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    title: string;
    subtitle?: string;
    width?: number;
    /** A question that needs an answer. */
    alert?: boolean;
    onClose: () => void;
    onSubmit?: () => void;
    children: Snippet;
    footer?: Snippet;
  }
  let { title, subtitle = "", width = 460, alert = false, onClose, onSubmit, children, footer }: Props = $props();

  const uid = $props.id();
  const me = Symbol("dialog");
  let card = $state<HTMLElement>();
  let pressedOutside = false;

  const FOCUSABLE =
    "button:not(:disabled):not([tabindex=\"-1\"]), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex=\"0\"]";
  const stops = () => [...(card?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])];

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    open.push(me);
    void tick().then(() => {
      if (!card || card.contains(document.activeElement)) return;
      const first =
        card.querySelector<HTMLElement>("[data-autofocus]") ??
        stops().find((el) => !el.closest("header")) ??
        card;
      first.focus({ preventScroll: true });
      if (first instanceof HTMLInputElement && first.type !== "checkbox") first.select();
    });
    return () => {
      open.splice(open.indexOf(me), 1);
      if (previous?.isConnected) previous.focus({ preventScroll: true });
    };
  });

  function onKey(e: KeyboardEvent) {
    // The editor below inserts instructions on single keys.
    e.stopPropagation();
    if (e.defaultPrevented) return;
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "Tab") {
      const all = stops();
      const at = all.indexOf(document.activeElement as HTMLElement);
      if (at < 0 || (e.shiftKey ? at === 0 : at === all.length - 1)) {
        e.preventDefault();
        all.at(e.shiftKey ? -1 : 0)?.focus();
      }
    }
  }

  /** A key pressed while the focus is lost still belongs to the dialog. */
  function onWindowKey(e: KeyboardEvent) {
    if (open.at(-1) !== me || card?.contains(e.target as Node)) return;
    card?.focus();
    onKey(e);
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    onSubmit?.();
  }
</script>

<svelte:window onkeydowncapture={onWindowKey} />

{#snippet content()}
  <header>
    <div class="titles">
      <h2 id="{uid}-title">{title}</h2>
      {#if subtitle}<p>{subtitle}</p>{/if}
    </div>
    {#if !alert}
      <button type="button" class="close" aria-label={t("Zamknij")} title={t("Zamknij (Esc)")} onclick={onClose}
        ><Icon name="x" size={16} /></button
      >
    {/if}
  </header>
  <div class="body" id="{uid}-body">{@render children()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
{/snippet}

<div
  class="backdrop"
  role="presentation"
  onpointerdown={(e) => (pressedOutside = e.target === e.currentTarget)}
  onclick={(e) => {
    // Marking text and letting go beside the box must not close it.
    if (pressedOutside && e.target === e.currentTarget) onClose();
  }}
  onkeydown={onKey}
>
  <div
    class="card"
    role={alert ? "alertdialog" : "dialog"}
    aria-modal="true"
    aria-labelledby="{uid}-title"
    aria-describedby={alert ? `${uid}-body` : undefined}
    tabindex="-1"
    style="width:min({width}px, 100%)"
    bind:this={card}
  >
    {#if onSubmit}
      <form novalidate onsubmit={submit}>{@render content()}</form>
    {:else}
      {@render content()}
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1200;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    background: var(--bg-overlay);
    cursor: default;
  }
  .card,
  form {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .card {
    box-sizing: border-box;
    max-height: 100%;
    background: var(--bg-card);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    outline: none;
    font-size: 12.5px;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 12px 4px 18px;
    flex-shrink: 0;
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
    line-height: 1.35;
    color: var(--text-strong);
  }
  .titles p {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .close {
    flex-shrink: 0;
    display: inline-grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
  }
  .close:hover {
    background: var(--bg-hover);
    color: var(--text-strong);
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 10px 18px 18px;
    min-height: 0;
    overflow: auto;
    line-height: 1.45;
  }
  .body :global(p) {
    margin: 0;
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 11px 18px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-card-2);
    flex-shrink: 0;
  }
</style>
