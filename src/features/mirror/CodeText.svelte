<script lang="ts">
  /** A network in SCL or STL with numbers of the lines. */
  import { pieces } from "./codeText";
  import { mirror } from "./mirror.svelte";

  let { text }: { text: string } = $props();
  const parts = $derived(pieces(text));
  const lines = $derived(text.split("\n").length);
</script>

<div class="code">
  <pre class="lines" aria-hidden="true">{Array.from({ length: lines }, (_, i) => i + 1).join("\n")}</pre>
  <pre class="text">{#each parts as p, i (i)}{#if p.kind === "global" && mirror.byName.has(p.text.slice(1, -1).toLowerCase())}<button
          type="button"
          class="global link"
          onclick={() => mirror.goTo(p.text)}>{p.text}</button
        >{:else}<span class={p.kind}>{p.text}</span>{/if}{/each}</pre>
</div>

<style>
  .code {
    display: flex;
    gap: 12px;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
  }
  pre {
    margin: 0;
    font: inherit;
  }
  .lines {
    color: var(--text-faint);
    text-align: right;
    user-select: none;
  }
  .word {
    color: var(--accent-text);
    font-weight: 700;
  }
  .comment {
    color: var(--green-text);
    font-style: italic;
  }
  .text .text,
  .number {
    color: var(--purple);
  }
  .local {
    color: var(--text-strong);
  }
  .global {
    color: var(--amber-text);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
