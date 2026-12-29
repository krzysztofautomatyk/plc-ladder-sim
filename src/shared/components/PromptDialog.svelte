<script lang="ts" module>
  export interface PromptRequest {
    title: string;
    subtitle?: string;
    label: string;
    value?: string;
    hint?: string;
    placeholder?: string;
    confirmLabel?: string;
    maxlength?: number;
    /** Asks for a whole number: nothing else can be typed. */
    number?: { min: number; max: number };
    /** Why the text cannot be used, else null. */
    check?: (text: string) => string | null;
  }
</script>

<script lang="ts">
  /** Asks for one line of text. */
  import { t } from "../i18n/index.svelte";
  import { untrack } from "svelte";
  import { onlyAllowed } from "../lib/onlyAllowed";
  import { numberRule, rangeText, wholeNumber } from "../lib/typingRules";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    subtitle,
    label,
    value = "",
    hint = "",
    placeholder = "",
    confirmLabel = t("Zapisz"),
    maxlength = 80,
    number,
    check,
    onAnswer,
  }: PromptRequest & { onAnswer: (text: string | null) => void } = $props();

  const uid = $props.id();
  // The draft belongs to the person who types, not to later values.
  let draft = $state(untrack(() => value));
  let touched = $state(false);
  /** Why the last key was not let in; gone with the next good one. */
  let refused = $state("");
  const text = $derived(draft.trim());
  const range = $derived(number ? rangeText(number.min, number.max) : "");
  const error = $derived.by(() => {
    if (!text) return "";
    if (number && wholeNumber(text, number.min, number.max) === null) return range;
    return check?.(text) ?? "";
  });
  const note = $derived(refused || (touched && error));
  const rule = $derived(number ? numberRule(number.min, number.max) : { accepts: () => true });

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
      inputmode={number ? "numeric" : undefined}
      use:onlyAllowed={{ ...rule, refused: () => (refused = range) }}
      data-autofocus
      bind:value={draft}
      {maxlength}
      {placeholder}
      autocomplete="off"
      spellcheck="false"
      aria-invalid={!!note}
      aria-describedby="{uid}-note"
      oninput={() => {
        touched = true;
        refused = "";
      }}
    />
    <span id="{uid}-note" class:error={!!note}>{note || hint || range}</span>
  </div>
  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={() => onAnswer(null)}>{t("Anuluj")}</button>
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
