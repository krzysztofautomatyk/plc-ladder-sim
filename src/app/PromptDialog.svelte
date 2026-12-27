<script lang="ts">
  /** Small accessible text prompt (WKWebView-safe replacement for window.prompt). */
  import Icon from "../shared/components/Icon.svelte";

  interface Props {
    title: string;
    label: string;
    value?: string;
    confirmLabel?: string;
    placeholder?: string;
    onConfirm: (value: string) => void;
    onCancel: () => void;
  }
  let {
    title,
    label,
    value = "",
    confirmLabel = "OK",
    placeholder = "",
    onConfirm,
    onCancel,
  }: Props = $props();

  let draft = $state("");
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    draft = value;
  });
  $effect(() => {
    if (inputEl) {
      inputEl.focus();
      inputEl.select();
    }
  });

  function submit(e?: Event) {
    e?.preventDefault();
    const clean = draft.trim();
    if (!clean) return;
    onConfirm(clean);
  }
</script>

<div
  class="modal-backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onCancel();
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") onCancel();
  }}
>
  <div
    class="modal-card prompt-card"
    role="dialog"
    aria-modal="true"
    aria-labelledby="prompt-title"
  >
    <form onsubmit={submit}>
    <header class="force-hdr">
      <h3 id="prompt-title">{title}</h3>
      <button type="button" class="force-x" title="Close" aria-label="Close" onclick={onCancel}>
        <Icon name="x" size={15} />
      </button>
    </header>
    <div class="force-body">
      <label class="force-field">
        <span>{label}</span>
        <input
          class="force-input"
          bind:this={inputEl}
          bind:value={draft}
          maxlength="80"
          {placeholder}
          autocomplete="off"
          spellcheck="false"
        />
      </label>
    </div>
    <footer class="force-ftr">
      <button type="button" class="tia-btn" onclick={onCancel}>Cancel</button>
      <button type="submit" class="tia-btn tia-btn-primary" disabled={!draft.trim()}>
        {confirmLabel}
      </button>
    </footer>
    </form>
  </div>
</div>

<style>
  .prompt-card {
    width: min(420px, calc(100vw - 32px));
  }
  .prompt-card form {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
</style>
