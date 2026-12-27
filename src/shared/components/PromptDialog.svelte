<script lang="ts" module>
  export interface PromptRequest {
    title: string;
    subtitle?: string;
    label: string;
    value?: string;
    hint?: string;
    placeholder?: string;
    confirmLabel?: string;
    /** Why the text cannot be used, else null. */
    check?: (text: string) => string | null;
  }

  /** `check` for a 16-bit register. */
  export function wordError(text: string): string | null {
    return /^\d+$/.test(text) && Number(text) <= 65535 ? null : "Podaj liczbę całkowitą od 0 do 65535.";
  }
</script>

<script lang="ts">
  /** Asks for one line of text. */
  import { untrack } from "svelte";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    subtitle,
    label,
    value = "",
    hint = "",
    placeholder = "",
    confirmLabel = "Zapisz",
    check,
    onAnswer,
  }: PromptRequest & { onAnswer: (text: string | null) => void } = $props();

  const uid = $props.id();
  // The draft belongs to the person who types, not to later values.
  let draft = $state(untrack(() => value));
  let touched = $state(false);
  const text = $derived(draft.trim());
  const error = $derived(text ? (check?.(text) ?? "") : "");

  function submit() {
    touched = true;
    if (text && !error) onAnswer(text);
  }
</script>

<Dialog {title} {subtitle} width={420} onClose={() => onAnswer(null)} onSubmit={submit}>
  <div class="field">
    <label for="{uid}-in">{label}</label>
    <input
      id="{uid}-in"
      type="text"
      data-autofocus
      bind:value={draft}
      maxlength="80"
      {placeholder}
      autocomplete="off"
      spellcheck="false"
      aria-invalid={touched && !!error}
      aria-describedby="{uid}-note"
      oninput={() => (touched = true)}
    />
    <span id="{uid}-note" class:error={touched && error}>{touched && error ? error : hint}</span>
  </div>
  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={() => onAnswer(null)}>Anuluj</button>
    <button type="submit" class="tia-btn tia-btn-primary" disabled={!text || !!error}>{confirmLabel}</button>
  {/snippet}
</Dialog>

<style>
  .field {
    display: grid;
    gap: 5px;
  }
  label {
    font-weight: 600;
  }
  input {
    min-height: 34px;
    font-size: 13px;
  }
  input[aria-invalid="true"] {
    border-color: var(--red);
  }
  span {
    font-size: 12px;
    color: var(--text-muted);
  }
  span:empty {
    display: none;
  }
  .error {
    color: var(--red-text);
  }
</style>
