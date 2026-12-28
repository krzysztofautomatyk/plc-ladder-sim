<script lang="ts">
  /** Text of one cell: Enter or leaving it accepts, Escape gives up, a refusal stays with its reason. */
  let {
    value,
    label,
    accept,
    mono = false,
    placeholder = "",
    readonly = false,
  }: {
    value: string;
    label: string;
    /** Why the text cannot be taken, else empty. */
    accept: (text: string) => string | Promise<string>;
    mono?: boolean;
    placeholder?: string;
    readonly?: boolean;
  } = $props();

  let typed = $state<string | null>(null);
  let error = $state("");

  async function finish() {
    if (typed === null) return;
    const text = typed;
    if (text === value) {
      typed = null;
      error = "";
      return;
    }
    error = await accept(text);
    if (!error) typed = null;
  }
</script>

<input
  value={typed ?? value}
  {placeholder}
  {readonly}
  class:mono
  aria-label={label}
  aria-invalid={!!error}
  title={error || value || undefined}
  autocomplete="off"
  spellcheck="false"
  oninput={(e) => {
    typed = e.currentTarget.value;
    error = "";
  }}
  onblur={finish}
  onkeydown={(e) => {
    if (e.key === "Enter") void finish();
    if (e.key === "Escape") {
      typed = null;
      error = "";
    }
  }}
/>
{#if error}<small role="alert">{error}</small>{/if}

<style>
  input {
    width: 100%;
    min-width: 0;
  }
  .mono {
    font-family: var(--font-mono);
  }
  input[aria-invalid="true"] {
    border-color: var(--red);
  }
  small {
    display: block;
    color: var(--red-text);
    white-space: normal;
  }
</style>
