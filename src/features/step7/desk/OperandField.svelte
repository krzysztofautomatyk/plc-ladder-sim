<script lang="ts">
  /** The field for an operand, over the network: names are offered while one types, Enter goes on to the next empty place. */
  import { t } from "../../../shared/i18n/index.svelte";
  import type { Desk, Entry } from "./desk.svelte";

  let { desk, entry }: { desk: Desk; entry: Entry } = $props();
  // svelte-ignore state_referenced_locally
  let text = $state(entry.text);
  // While the field goes away, `entry` is the one of the next field.
  // svelte-ignore state_referenced_locally
  const mine = entry;
  let at = $state(-1);
  let shut = $state(false);
  // The whole name is there already: nothing has to be offered before it changes.
  const all = $derived(shut ? [] : desk.offers(text));
  const shown = $derived(all.length === 1 && all[0]!.text === text ? [] : all);
  const width = 260;
  const left = $derived(Math.max(8, Math.min(entry.x, window.innerWidth - width - 12)));
  const top = $derived(Math.min(entry.y, window.innerHeight - 60));
  let left_ = false;

  function start(node: HTMLInputElement) {
    node.focus({ preventScroll: true });
    if (mine.whole) node.select();
    else node.setSelectionRange(text.length, text.length);
  }
  function done(then: "next" | "stay" | "back") {
    if (left_) return;
    left_ = true;
    desk.commit(text, then, mine);
  }
  function take(offer: string) {
    text = offer;
    at = -1;
    // Behind a data block its members follow.
    if (!offer.endsWith(".")) done("next");
  }
  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    const chosen = shown[at];
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      shut = false;
      at = (at + (e.key === "ArrowDown" ? 1 : -1) + shown.length + 1) % (shown.length + 1);
      if (at === shown.length) at = -1;
    } else if (e.key === "Enter" || e.key === "Tab") {
      e.preventDefault();
      if (chosen) take(chosen.text);
      else done(e.shiftKey ? "back" : "next");
    } else if (e.key === "Escape") {
      e.preventDefault();
      if (shown.length && at >= 0) at = -1;
      else {
        left_ = true;
        desk.giveUp();
      }
    } else if (/^F\d+$/.test(e.key)) {
      // The next instruction: this operand is finished.
      done("stay");
      const net = document.querySelector<HTMLElement>(`[data-net="${CSS.escape(mine.sheet)}"]`);
      net?.dispatchEvent(new KeyboardEvent("keydown", { key: e.key, shiftKey: e.shiftKey, altKey: e.altKey, bubbles: true, cancelable: true }));
      e.preventDefault();
    }
  }
</script>

<div class="field" style:left="{left}px" style:top="{top}px" style:width="{width}px">
  <input
    use:start
    bind:value={text}
    oninput={() => ((at = -1), (shut = false))}
    {onkeydown}
    onblur={() => done("stay")}
    aria-label={entry.pin === "instance" ? t("Instancja") : t("Zmienna przy {0}", entry.pin)}
    placeholder={entry.pin === "label" ? t("etykieta") : t("zmienna, adres albo wartość")}
    role="combobox"
    aria-expanded={shown.length > 0}
    aria-controls="operand-offers"
    aria-autocomplete="list"
    aria-activedescendant={shown[at] ? `operand-offer-${at}` : undefined}
    spellcheck="false"
    autocomplete="off"
  />
  {#if shown.length}
    <ul id="operand-offers" role="listbox">
      {#each shown as o, i (o.text)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="operand-offer-{i}" role="option" aria-selected={i === at} class:on={i === at} onpointerdown={(e) => { e.preventDefault(); take(o.text); }}>
          <span class:local={o.text.startsWith("#")}>{o.text}</span><small>{o.type} {o.note}</small>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .field {
    position: fixed;
    z-index: 40;
    font-family: var(--font-mono);
    font-size: 14px;
  }
  input {
    width: 100%;
    font: inherit;
  }
  ul {
    max-height: 260px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    border: 1px solid var(--accent);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
  }
  li {
    display: grid;
    padding: 4px 8px;
    cursor: pointer;
  }
  li:hover,
  li.on {
    background: var(--accent-soft);
  }
  .local {
    color: var(--green-text);
  }
  small {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
