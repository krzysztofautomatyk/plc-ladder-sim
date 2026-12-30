<script lang="ts">
  /** A variable or a condition of the program: offers names while one types and says what it is now. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { tick } from "svelte";
  import { hintsFor, operandBefore, type Hint } from "../../mirror/names";
  import { mirror } from "../../mirror/mirror.svelte";
  import { s7 } from "../../sim7/s7.svelte";

  interface Props {
    value: string;
    onchange: (value: string) => void;
    label: string;
    placeholder?: string;
    /** Only a variable: nothing is computed from it. */
    single?: boolean;
    /** Answers like `@run` that belong to a drive. */
    drive?: boolean;
    /** Not a condition of the CPU, for example with `{on}` in it. */
    silent?: boolean;
  }
  let { value, onchange, label, placeholder = "", single = false, drive = false, silent = false }: Props = $props();

  const uid = $props.id();
  let input = $state<HTMLInputElement>();
  let draft = $state<string | null>(null);
  let at = $state(0);
  let open = $state(false);
  let chosen = $state(0);
  const text = $derived(draft ?? value);
  const operand = $derived(operandBefore(text.slice(0, at)));
  const DRIVE: Hint[] = ["@run", "@ready", "@fault", "@dead"].map((name) => ({ name, type: t("napęd"), inner: false }));
  const hints = $derived.by(() => {
    if (!open) return [];
    if (drive && /^@\w*$/.test(text)) return DRIVE.filter((h) => h.name.startsWith(text));
    return hintsFor(operand).filter((h) => h.name !== operand);
  });
  const asks = $derived(!silent && !!value.trim() && !value.startsWith("@") && !value.includes("{"));
  $effect(() => {
    if (asks) return s7.wantSaid([value]);
  });
  const now = $derived(asks && s7.on ? s7.said.get(value) : undefined);
  const marked = $derived(mirror.selected && !mirror.selected.startsWith("#") ? mirror.selected : "");

  function follow() {
    at = input?.selectionStart ?? text.length;
  }
  function done() {
    const next = draft?.trim();
    draft = null;
    open = false;
    if (next !== undefined && next !== value) onchange(next);
  }
  async function take(h: Hint) {
    const start = h.name.startsWith("@") ? 0 : at - operand.length;
    const name = h.inner ? `${h.name}${/^Array/i.test(h.type) ? "" : "."}` : h.name;
    draft = text.slice(0, start) + name + text.slice(at);
    chosen = 0;
    open = h.inner;
    await tick();
    input?.focus();
    input?.setSelectionRange(start + name.length, start + name.length);
    follow();
  }
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (hints.length && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      chosen = (chosen + (e.key === "ArrowDown" ? 1 : hints.length - 1)) % hints.length;
      e.preventDefault();
    } else if (hints.length && e.key === "Tab" && !e.shiftKey) {
      e.preventDefault();
      void take(hints[Math.min(chosen, hints.length - 1)]!);
    } else if (e.key === "Enter") done();
    else if (e.key === "Escape") {
      if (hints.length) open = false;
      else draft = null;
    }
  }
</script>

<span class="var" class:wrong={!!now?.error}>
  <input
    type="text"
    bind:this={input}
    aria-label={label}
    placeholder={placeholder || (single ? t("\"DB\".zmienna") : t("\"DB\".praca AND NOT \"Tag\""))}
    spellcheck="false"
    autocomplete="off"
    role="combobox"
    aria-expanded={hints.length > 0}
    aria-controls="{uid}-list"
    aria-autocomplete="list"
    aria-activedescendant={hints[chosen] ? `${uid}-${chosen}` : undefined}
    value={text}
    oninput={(e) => ((draft = e.currentTarget.value), (open = true), (chosen = 0), follow())}
    onkeyup={follow}
    onclick={follow}
    onkeydown={key}
    onblur={done}
  />
  {#if marked && draft === null && !value}
    <button type="button" class="mark" title={t("Wstaw zmienną zaznaczoną w bloku")} onclick={() => onchange(marked)}>{t("Wstaw {0}", marked)}</button>
  {/if}
  {#if now}<small class:on={now.holds} title={now.error ?? ""}>{now.error ? t("Nie ma w programie: {0}", now.error) : t("teraz {0}", now.value)}</small>{/if}
  {#if hints.length}
    <ul id="{uid}-list" role="listbox" aria-label={t("Podpowiedzi")}>
      {#each hints as h, i (h.name)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="{uid}-{i}" role="option" aria-selected={i === chosen} class:chosen={i === chosen} onmousedown={(e) => (e.preventDefault(), void take(h))}><span>{h.name}</span><i>{h.type}</i></li>
      {/each}
    </ul>
  {/if}
</span>

<style>
  .var {
    position: relative;
    display: grid;
    flex: 1;
    gap: 2px;
    min-width: 0;
  }
  input {
    width: 100%;
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .wrong input {
    border-color: var(--red);
  }
  small {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small.on {
    color: var(--green-text);
    font-weight: 600;
  }
  .wrong small {
    color: var(--red-text);
    white-space: normal;
  }
  .mark {
    justify-self: start;
    max-width: 100%;
    overflow: hidden;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font-size: 14px;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  ul {
    position: absolute;
    z-index: 30;
    top: 28px;
    right: 0;
    width: max(100%, 300px);
    max-height: 220px;
    margin: 0;
    padding: 4px;
    overflow: auto;
    border: 1px solid var(--border-strong);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
    list-style: none;
  }
  li {
    display: flex;
    gap: 8px;
    justify-content: space-between;
    padding: 3px 6px;
    font-family: var(--font-mono);
    font-size: 14px;
    cursor: pointer;
  }
  li span {
    overflow-wrap: anywhere;
  }
  li i {
    color: var(--text-muted);
    font-style: normal;
  }
  li.chosen,
  li:hover {
    background: var(--bg-active);
  }
</style>
