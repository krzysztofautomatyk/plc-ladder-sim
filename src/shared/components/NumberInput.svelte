<script lang="ts">
  /**
   * Text box for a whole number. It takes digits up to `max` only; an unfinished
   * value goes back to the one before. ↑ and ↓ change it by `step`.
   * (`type="number"` would let in letters in WebKit and any size everywhere.)
   */
  import { onlyAllowed } from "../lib/onlyAllowed";
  import { numberRule, rangeText, wholeNumber } from "../lib/typingRules";

  interface Props {
    value: number | null | undefined;
    min?: number;
    max: number;
    step?: number;
    label: string;
    /** Where the range comes from, shown with the range when a key is refused. */
    hint?: string;
    title?: string;
    disabled?: boolean;
    class?: string;
    style?: string;
    /** Every good value, while it is typed. */
    oninput?: (n: number) => void;
    /** A new value, once: on Enter, ↑, ↓ or when the field is left. */
    onchange?: (n: number) => void;
    onEnter?: () => void;
  }
  let {
    value,
    min = 0,
    max,
    step = 1,
    label,
    hint = "",
    title,
    disabled = false,
    class: className = "",
    style,
    oninput,
    onchange,
    onEnter,
  }: Props = $props();

  const uid = $props.id();
  let input = $state<HTMLInputElement>();
  /** The text while somebody types, else null: then the box follows `value`. */
  let draft = $state<string | null>(null);
  let before: number | null = null;
  let why = $state<{ text: string; x: number; y: number } | null>(null);

  const shown = $derived(draft ?? (value == null ? "" : String(value)));
  const range = $derived([rangeText(min, max), hint].filter(Boolean).join(" "));

  function type(text: string) {
    if (draft === null) before = value ?? null;
    draft = text;
    why = null;
    const n = wholeNumber(text, min, max);
    if (n !== null) oninput?.(n);
  }

  function commit() {
    why = null;
    if (draft === null) return;
    const n = wholeNumber(draft, min, max);
    draft = null;
    if (n === null) {
      if (before !== null && before !== value) oninput?.(before);
    } else if (n !== before) onchange?.(n);
    // The box can still hold the draft when typing and leaving come in one go.
    if (input) input.value = shown;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      const now = Number(shown) || 0;
      type(String(Math.min(max, Math.max(min, now + (e.key === "ArrowUp" ? step : -step)))));
      commit();
    } else if (e.key === "Enter") {
      e.preventDefault();
      commit();
      onEnter?.();
    } else if (e.key === "Escape" && draft !== null) {
      e.stopPropagation();
      draft = "";
      commit();
    }
  }

  function refused() {
    const box = input?.getBoundingClientRect();
    if (box) why = { text: range, x: box.left, y: box.bottom + 4 };
  }
</script>

<input
  bind:this={input}
  use:onlyAllowed={{ ...numberRule(min, max), refused }}
  type="text"
  inputmode="numeric"
  autocomplete="off"
  spellcheck="false"
  class={className}
  {style}
  {disabled}
  title={title ?? range}
  role="spinbutton"
  aria-label={label}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={value ?? undefined}
  aria-invalid={draft !== null && wholeNumber(draft, min, max) === null}
  aria-describedby={why ? `${uid}-why` : undefined}
  value={shown}
  oninput={(e) => type(e.currentTarget.value)}
  onkeydown={onKey}
  onblur={commit}
/>
{#if why}
  <span class="why" id="{uid}-why" role="alert" style="left:{why.x}px;top:{why.y}px">{why.text}</span>
{/if}

<style>
  .why {
    position: fixed;
    z-index: 1300;
    max-width: 260px;
    padding: 5px 9px;
    font-size: 12px;
    font-weight: 600;
    text-align: left;
    white-space: normal;
    color: var(--red-text);
    background: var(--bg-card);
    border: 1px solid var(--red);
    box-shadow: var(--shadow-lg);
    pointer-events: none;
  }
</style>
