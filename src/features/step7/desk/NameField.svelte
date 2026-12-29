<script lang="ts">
  /** A line of text in which names of variables, blocks and steps are offered while one types. */
  import type { Offer, Scope } from "../model/operands";
  import { offers } from "../model/operands";

  let { value, label, hint = "", scope, more = [], change, keys, take }: {
    value: string;
    label: string;
    hint?: string;
    scope: () => Scope;
    /** Other names that fit, such as steps. */
    more?: Offer[];
    change: (text: string) => void;
    /** Keys that the table around it wants. */
    keys?: (e: KeyboardEvent) => boolean;
    /** The element, so that a new row can be written at once. */
    take?: (el: HTMLInputElement) => void;
  } = $props();
  let el = $state<HTMLInputElement>();
  let caret = $state(0);
  let open = $state(false);
  let at = $state(-1);
  $effect(() => {
    if (el) take?.(el);
  });
  const word = $derived(value.slice(0, caret).match(/(?:#?(?:"[^"]*"?|[\p{L}\d_[\]%])+(?:\.(?:"[^"]*"?|[\p{L}\d_[\]%]*))*)$/u)?.[0] ?? "");
  const found = $derived.by(() => {
    if (!open || !word) return [];
    const wanted = word.toLowerCase();
    return [...more.filter((o) => o.text.toLowerCase().startsWith(wanted)), ...offers(word, "", scope(), 10)].filter((o) => o.text !== word).slice(0, 12);
  });
  const seen = () => (caret = el!.selectionStart ?? value.length);
  function put(offer: Offer) {
    const start = caret - word.length;
    change(value.slice(0, start) + offer.text + value.slice(caret));
    caret = start + offer.text.length;
    open = offer.text.endsWith(".");
    at = -1;
    requestAnimationFrame(() => el?.setSelectionRange(caret, caret));
  }
  function onkeydown(e: KeyboardEvent) {
    if (found.length && ["ArrowDown", "ArrowUp"].includes(e.key) && !e.altKey) {
      at = (at + (e.key === "ArrowDown" ? 1 : found.length)) % found.length;
    } else if (found[at] && (e.key === "Enter" || e.key === "Tab")) put(found[at]);
    else if (found.length && e.key === "Escape") open = false;
    else if (!keys?.(e)) return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<span class="field">
  <input bind:this={el} {value} aria-label={label} placeholder={hint} spellcheck="false" autocomplete="off" oninput={(e) => { seen(); open = true; at = -1; change(e.currentTarget.value); }} onclick={seen} onblur={() => (open = false)} {onkeydown} />
  {#if found.length}
    <ul role="listbox" aria-label={label}>
      {#each found as o, i (`${o.text}|${i}`)}
        <li role="option" aria-selected={i === at} class:on={i === at} onpointerdown={(e) => { e.preventDefault(); put(o); }}><span>{o.text}</span><small>{o.type} {o.note}</small></li>
      {/each}
    </ul>
  {/if}
</span>

<style>
  .field {
    position: relative;
    display: block;
    font-family: var(--font-mono);
    font-size: 14px;
  }
  input {
    width: 100%;
    font: inherit;
  }
  ul {
    position: absolute;
    z-index: 8;
    top: 100%;
    left: 0;
    min-width: 100%;
    margin: 0;
    padding: 0;
    border: 1px solid var(--accent);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
    list-style: none;
  }
  li {
    display: flex;
    gap: 14px;
    justify-content: space-between;
    padding: 2px 8px;
    white-space: nowrap;
    cursor: pointer;
  }
  li:hover,
  .on {
    background: var(--accent-soft);
  }
  small {
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
