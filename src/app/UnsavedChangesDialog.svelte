<script lang="ts">
  /**
   * Asks before unsaved edits are thrown away. Own markup, because WKWebView
   * does not guarantee `window.confirm`.
   */
  import { onMount } from "svelte";

  let { labels, onAnswer }: { labels: string[]; onAnswer: (discard: boolean) => void } = $props();

  let keep: HTMLButtonElement | undefined = $state();
  let discard: HTMLButtonElement | undefined = $state();

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    keep?.focus();
    return () => {
      // Nobody may be left waiting. After an answer this does nothing.
      onAnswer(false);
      previous?.focus?.();
    };
  });

  /**
   * Captured on the window: the editor inserts instructions on single keys,
   * wherever the focus is.
   */
  function onKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      onAnswer(false);
    } else if (e.key === "Tab") {
      e.preventDefault();
      (document.activeElement === keep ? discard : keep)?.focus();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<!-- A click beside the box means Keep editing; Esc does the same from the keyboard. -->
<div
  class="backdrop"
  role="presentation"
  onclick={(e) => e.target === e.currentTarget && onAnswer(false)}
>
  <div
    class="dlg"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="unsaved-title"
    aria-describedby="unsaved-body"
  >
    <div class="dlg-h">
      <h2 id="unsaved-title">Discard unsaved changes?</h2>
    </div>
    <div class="dlg-b" id="unsaved-body">
      <p>These changes will be lost:</p>
      <ul>
        {#each labels as label}
          <li>{label}</li>
        {/each}
      </ul>
    </div>
    <div class="dlg-f">
      <button
        type="button"
        class="tia-btn tia-btn-primary"
        bind:this={keep}
        onclick={() => onAnswer(false)}>Keep editing</button
      >
      <button type="button" class="tia-btn" bind:this={discard} onclick={() => onAnswer(true)}
        >Discard changes</button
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
