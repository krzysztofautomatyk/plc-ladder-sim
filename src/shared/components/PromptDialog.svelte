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
    /** A slider and buttons for the number as well. */
    slider?: boolean;
    /** Why the text cannot be used, else null. */
    check?: (text: string) => string | null;
  }
</script>

<script lang="ts">
  /** Asks for one line of text. */
  import Field from "./Field.svelte";
  import Button from "./Button.svelte";
  import { t } from "../i18n/index.svelte";
  import { untrack } from "svelte";
  import { onlyAllowed } from "../lib/onlyAllowed";
  import { numberRule, rangeText, wholeNumber } from "../lib/typingRules";
  import Dialog from "./Dialog.svelte";
  import ValueSlider from "./ValueSlider.svelte";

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
    slider = false,
    check,
    onAnswer,
  }: PromptRequest & { onAnswer: (text: string | null) => void } = $props();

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
  <Field {label} hint={hint || range} error={note || ""}>
    {#snippet children(id, describedby)}
    <input
      {id}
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
      aria-describedby={describedby}
      oninput={() => {
        touched = true;
        refused = "";
      }}
    />
    {/snippet}
  </Field>
  {#if number && slider}
    <ValueSlider value={Number(text) || 0} {...number} {label} onchange={(n) => ((draft = String(n)), (touched = true), (refused = ""))} />
  {/if}
  {#snippet footer()}
    <Button onclick={() => onAnswer(null)}>{t("Anuluj")}</Button>
    <Button type="submit" kind="primary" disabled={!text || !!error}>{confirmLabel}</Button>
  {/snippet}
</Dialog>
