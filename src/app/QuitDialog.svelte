<script lang="ts">
  /**
   * Asks before File → Zakończ closes the application. Own markup, because
   * WKWebView does not guarantee `window.confirm`. Unsaved edits are named, so
   * that nobody loses them without knowing.
   */
  import { onMount } from "svelte";

  let {
    labels = [],
    onCancel,
    onConfirm,
  }: {
    labels?: string[];
    onCancel: () => void;
    onConfirm: () => void;
  } = $props();

  let cancel: HTMLButtonElement | undefined = $state();
  let confirm: HTMLButtonElement | undefined = $state();

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    cancel?.focus();
    return () => previous?.focus?.();
  });

  /** Captured on the window: the editor inserts instructions on single keys. */
  function onKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
    } else if (e.key === "Tab") {
      e.preventDefault();
      (document.activeElement === cancel ? confirm : cancel)?.focus();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<!-- A click beside the box cancels; Esc does the same from the keyboard. -->
<div
  class="backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && onCancel()}
>
  <div
    class="dlg"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="quit-title"
    aria-describedby="quit-body"
  >
    <div class="dlg-h">
      <h2 id="quit-title">Zakończyć aplikację?</h2>
    </div>
    <div class="dlg-b" id="quit-body">
      {#if labels.length > 0}
        <p>Masz niezapisane zmiany, które zostaną utracone:</p>
        <ul>
          {#each labels as label}
            <li>{label}</li>
          {/each}
        </ul>
      {:else}
        <p>Czy na pewno zakończyć PLC Ladder Simulator Pro?</p>
      {/if}
    </div>
    <div class="dlg-f">
      <button
        type="button"
        class="tia-btn tia-btn-primary"
        bind:this={cancel}
        onclick={onCancel}>Anuluj</button
      >
      <button type="button" class="tia-btn" bind:this={confirm} onclick={onConfirm}
        >{labels.length > 0 ? "Zakończ bez zapisywania" : "Zakończ"}</button
      >
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    /* Above the element properties dialog (99999). */
    z-index: 100000;
    background: rgba(15, 25, 35, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .dlg {
    width: min(420px, 100%);
    background: var(--bg-card-2);
    border: 1px solid var(--border);
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
    border-radius: 3px;
  }
  .dlg-h {
    padding: 12px 14px;
    background: var(--bg-chrome);
    color: var(--text-strong);
  }
  .dlg-h h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
  }
  .dlg-b {
    padding: 12px 14px;
    font-size: 12px;
    color: var(--text);
  }
  .dlg-b p {
    margin: 0 0 6px;
  }
  .dlg-b ul {
    margin: 0;
    padding-left: 18px;
  }
  .dlg-f {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 14px;
    border-top: 1px solid var(--border);
    background: var(--bg-card-2);
  }
</style>
