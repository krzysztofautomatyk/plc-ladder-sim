<script lang="ts">
  /** SCL and STL with colours, line numbers and names that complete themselves. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { pieces } from "./codeText";

  let { text, names, change }: { text: string; names: string[]; change: (text: string) => void } = $props();
  let area = $state<HTMLTextAreaElement>();
  let at = $state(0);
  let marked = $state(0);
  let shut = $state(false);
  const parts = $derived(pieces(text));
  const lines = $derived(text.split("\n").length);
  /** The word that is being typed, from its `#` or quote on. */
  const word = $derived(text.slice(0, at).match(/(#"?|")[^"\s;:=()[\],+*/<>&-]*$/)?.[0] ?? "");
  const found = $derived.by(() => {
    if (shut || word.length < 2) return [];
    const wanted = word.toLowerCase();
    return names.filter((n) => n.toLowerCase().startsWith(wanted) && n !== word).slice(0, 8);
  });

  function put(value: string, caret: number) {
    change(value);
    at = caret;
    requestAnimationFrame(() => area?.setSelectionRange(caret, caret));
  }
  const complete = (name: string) => put(text.slice(0, at - word.length) + name + text.slice(at), at - word.length + name.length);
  function key(e: KeyboardEvent) {
    if (found.length && ["ArrowDown", "ArrowUp", "Enter", "Tab"].includes(e.key)) {
      e.preventDefault();
      if (e.key === "ArrowDown") marked = (marked + 1) % found.length;
      else if (e.key === "ArrowUp") marked = (marked + found.length - 1) % found.length;
      else complete(found[Math.min(marked, found.length - 1)]!);
    } else if (e.key === "Escape") shut = true;
    else if (e.key === "Tab") {
      e.preventDefault();
      const { selectionStart: a, selectionEnd: b } = area!;
      put(`${text.slice(0, a)}    ${text.slice(b)}`, a + 4);
    }
  }
</script>

<div class="code">
  <pre class="lines" aria-hidden="true">{Array.from({ length: lines }, (_, i) => i + 1).join("\n")}</pre>
  <div class="text">
    <pre aria-hidden="true">{#each parts as p, i (i)}<span class={p.kind}>{p.text}</span>{/each}{"\n"}</pre>
    <textarea
      bind:this={area}
      aria-label={t("Kod")}
      spellcheck="false"
      autocapitalize="off"
      value={text}
      oninput={(e) => ((at = e.currentTarget.selectionStart), (marked = 0), (shut = false), change(e.currentTarget.value))}
      onclick={(e) => ((at = e.currentTarget.selectionStart), (shut = true))}
      onkeydown={key}
    ></textarea>
  </div>
  {#if found.length}
    <ul class="names">{#each found as n, i (n)}<li><button type="button" class:marked={i === marked} onmousedown={(e) => (e.preventDefault(), complete(n))}>{n}</button></li>{/each}</ul>
  {/if}
</div>

<style>
  .code {
    position: relative;
    display: flex;
    gap: 12px;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
  }
  pre {
    margin: 0;
    font: inherit;
    white-space: pre;
  }
  .lines {
    color: var(--text-faint);
    text-align: right;
    user-select: none;
  }
  .text {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 120px;
    overflow-x: auto;
  }
  textarea {
    position: absolute;
    inset: 0;
    width: 100%;
    min-width: max-content;
    height: 100%;
    padding: 0;
    border: 0;
    outline: none;
    resize: none;
    overflow: hidden;
    background: transparent;
    color: transparent;
    caret-color: var(--text);
    font: inherit;
    white-space: pre;
  }
  .word {
    color: var(--accent-text);
    font-weight: 700;
  }
  .comment {
    color: var(--green-text);
    font-style: italic;
  }
  span.text,
  .number {
    color: var(--purple);
  }
  .global {
    color: var(--amber-text);
  }
  .names {
    position: absolute;
    right: 8px;
    bottom: 8px;
    margin: 0;
    padding: 4px;
    border: 1px solid var(--accent);
    border-radius: 6px;
    background: var(--bg-card);
    list-style: none;
  }
  .names button {
    width: 100%;
    padding: 2px 8px;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .names .marked {
    background: var(--accent-soft, var(--bg-active));
  }
</style>
