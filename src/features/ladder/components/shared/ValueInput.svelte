<script lang="ts">
  /**
   * Text box for one value of an instruction. For addresses it lists matching
   * tags: ↓ and ↑ choose, Enter takes the chosen one.
   */
  import { onMount } from "svelte";
  import { plc } from "../../../../shared/stores/plc.svelte";
  import { suggestAddresses, type Suggestion } from "../../lib/addressSuggest";
  import type { FieldKind } from "../../lib/elementFields";
  import { fieldRule } from "../../lib/fieldTyping";
  import { onlyAllowed } from "../../../../shared/lib/onlyAllowed";

  interface Props {
    value: string;
    kind: FieldKind;
    label: string;
    id?: string;
    invalid?: boolean;
    describedBy?: string;
    placeholder?: string;
    /** On the diagram: small, focused at once, list open from the start. */
    inline?: boolean;
    /** Gets the focus when a dialog opens. */
    autofocus?: boolean;
    /** After a tag was taken from the list. */
    onPick?: () => void;
    /** Gets the text that the field did not let in. */
    onRefuse?: (text: string) => void;
    onkeydown?: (e: KeyboardEvent) => void;
    onblur?: () => void;
  }
  let {
    value = $bindable(),
    kind,
    label,
    id,
    invalid = false,
    describedBy,
    placeholder = "",
    inline = false,
    autofocus = false,
    onPick,
    onRefuse,
    onkeydown,
    onblur,
  }: Props = $props();

  const uid = $props.id();
  let input = $state<HTMLInputElement>();
  let open = $state(false);
  let typed = $state(false);
  let at = $state(-1);

  const rule = $derived(fieldRule(kind, plc.symbols, plc.memoryConfig));

  const list = $derived.by((): Suggestion[] => {
    if (!open || (kind !== "bit" && kind !== "word")) return [];
    // The text that was there first is not a search yet: offer everything.
    return suggestAddresses(typed ? value : "", plc.symbols, kind);
  });

  onMount(() => {
    if (!inline) return;
    input?.focus({ preventScroll: true });
    input?.select();
    open = true;
  });

  function take(s: Suggestion) {
    value = s.address;
    open = false;
    at = -1;
    onPick?.();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (kind !== "bit" && kind !== "word") return;
      e.preventDefault();
      if (!open) open = true;
      else if (list.length) at = (at + (e.key === "ArrowDown" ? 1 : at < 0 ? 0 : -1) + list.length) % list.length;
      return;
    }
    if (e.key === "Enter" && list[at]) {
      e.preventDefault();
      e.stopPropagation();
      take(list[at]!);
      return;
    }
    // In the dialog the first Escape closes the list only.
    if (e.key === "Escape" && !inline && list.length) {
      e.stopPropagation();
      open = false;
      return;
    }
    onkeydown?.(e);
  }
</script>

<span class="box" class:inline>
  <input
    bind:this={input}
    bind:value
    use:onlyAllowed={{ ...rule, refused: onRefuse }}
    {id}
    type="text"
    role="combobox"
    aria-label={label}
    aria-expanded={list.length > 0}
    aria-controls="{uid}-list"
    aria-activedescendant={list[at] ? `${uid}-${at}` : undefined}
    aria-invalid={invalid}
    aria-describedby={describedBy}
    class:invalid
    {placeholder}
    data-autofocus={autofocus ? "" : undefined}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    oninput={() => {
      typed = true;
      open = true;
      at = -1;
    }}
    onclick={() => (open = true)}
    onkeydown={onKey}
    onblur={() => {
      open = false;
      onblur?.();
    }}
  />
  {#if list.length}
    <ul id="{uid}-list" role="listbox" aria-label="Tagi">
      {#each list as s, i (s.address + s.name)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the arrow keys of the input do the same) -->
        <li
          id="{uid}-{i}"
          role="option"
          aria-selected={i === at}
          class:at={i === at}
          onpointerdown={(e) => e.preventDefault()}
          onclick={(e) => {
            e.stopPropagation();
            take(s);
          }}
        >
          <code>{s.address}</code>
          <span class="name">{s.name}</span>
          {#if s.comment && !inline}<small>{s.comment}</small>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</span>

<style>
  .box {
    position: relative;
    display: block;
  }
  input {
    width: 100%;
    box-sizing: border-box;
    min-height: 32px;
    padding: 4px 9px;
    font-family: var(--font-mono);
    font-size: 13px;
    font-weight: 600;
    color: var(--text-strong);
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    border-radius: 6px;
  }
  input:focus {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
    border-color: var(--accent);
  }
  input.invalid {
    border-color: var(--red);
  }
  input.invalid:focus {
    outline-color: var(--red);
  }
  .inline input {
    min-height: 20px;
    height: 20px;
    padding: 0 4px;
    font-size: 11px;
    text-align: center;
    border-radius: 3px;
  }
  ul {
    position: absolute;
    top: calc(100% + 3px);
    left: 0;
    z-index: 70;
    margin: 0;
    padding: 4px;
    list-style: none;
    min-width: 100%;
    max-height: 210px;
    overflow: auto;
    box-sizing: border-box;
    background: var(--bg-card);
    border: 1px solid var(--border-strong);
    border-radius: 7px;
    box-shadow: var(--shadow-lg);
    text-align: left;
  }
  .inline ul {
    min-width: 170px;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 9px;
    padding: 4px 7px;
    border-radius: 4px;
    font-size: 12px;
    color: var(--text);
    white-space: nowrap;
    cursor: pointer;
  }
  li:hover,
  li.at {
    background: var(--accent-soft);
  }
  code {
    font-family: var(--font-mono);
    font-weight: 700;
    color: var(--accent-text);
    min-width: 34px;
  }
  .name {
    font-weight: 600;
  }
  small {
    margin-left: auto;
    padding-left: 12px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
