<script lang="ts">
  /** A whole number that is changed with the mouse: a slider, and steps of 1, 10 and 100. */
  import { t } from "../i18n/index.svelte";
  import { STEPS, within } from "../lib/steps";

  let { value, min = 0, max, label, disabled = false, onchange }: {
    value: number;
    min?: number;
    max: number;
    label: string;
    disabled?: boolean;
    /** Every value while it slides; `done` with the one that stays. */
    onchange: (n: number, done: boolean) => void;
  } = $props();

  const now = $derived(within(value, min, max));
  const sign = (step: number) => (step > 0 ? `+${step}` : `−${-step}`);
</script>

<div class="slider" role="group" aria-label={label}>
  <div class="track">
    <small>{min}</small>
    <input
      type="range"
      {min}
      {max}
      step="1"
      {disabled}
      value={now}
      aria-label={label}
      oninput={(e) => onchange(Number(e.currentTarget.value), false)}
      onchange={(e) => onchange(Number(e.currentTarget.value), true)}
    />
    <small>{max}</small>
  </div>
  <div class="steps">
    {#each STEPS as step (step)}
      <button type="button" disabled={disabled || (step < 0 ? value <= min : value >= max)} aria-label={t("{0}: zmień o {1}", label, step)} onclick={() => onchange(within(value + step, min, max), true)}>{sign(step)}</button>
    {/each}
  </div>
</div>

<style>
  .slider {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .track {
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 24px;
    margin: 0;
    padding: 0;
    accent-color: var(--accent);
    cursor: pointer;
  }
  small {
    color: inherit;
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .steps {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 3px;
  }
  button {
    min-width: 0;
    height: 26px;
    padding: 0;
    border: 1px solid var(--border);
    background: var(--bg-card-2);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
