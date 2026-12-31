<script lang="ts">
  /** A network in SCL or STL with numbers of the lines. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { pieces } from "./codeText";
  import { mirror } from "../../mirror/mirror.svelte";
  import FormatText from "../../../shared/components/FormatText.svelte";
  import { besideLines, type LiveNet } from "../../sim7/live";
  import { touches } from "../../mirror/blocks/operands";

  let { text, language = "SCL", network = 0, live, act }: { /** A click on a variable while values are looked at, with either button. */ act?: (e: MouseEvent, name: string) => void; text: string; language?: string; network?: number; live?: LiveNet["lines"] } = $props();
  const block = $derived(mirror.items.get(mirror.current ?? 0)?.name ?? "");
  const beside = $derived(live ? besideLines(text, live) : null);
  const blockOf = (operand: string) => operand.match(/^"([^"]+)"/)?.[1] ?? "";
  /** Only a block with code is entered; a data block is a variable. */
  const isCode = (operand: string) => ["FB", "FC"].includes(mirror.byName.get(blockOf(operand).toLowerCase())?.class ?? "");
  const parts = $derived(pieces(text, language === "STL" ? "STL" : "SCL"));
  const lines = $derived(text.split("\n").length);
</script>

<div class="code">
  <pre class="lines" aria-hidden="true">{Array.from({ length: lines }, (_, i) => i + 1).join("\n")}</pre>
  <pre class="text">{#each parts as p, i (i)}{#if p.kind === "global" || p.kind === "local"}<button
          type="button"
          class="{p.kind} link"
          class:chosen={!!mirror.selected && touches(p.text, mirror.selected)}
          title={isCode(p.text) ? t("Wejdź do {0}", blockOf(p.text)) : act ? t("Kliknij, aby zmienić wartość. Prawy przycisk: wymuś") : t("Kliknij, aby zaznaczyć wszędzie; dwa razy, aby otworzyć blok")}
          onclick={(e) => (isCode(p.text) ? mirror.goTo(blockOf(p.text), network) : act ? act(e, p.text) : mirror.select(p.text))}
          oncontextmenu={(e) => !isCode(p.text) && act?.(e, p.text)}
          ondblclick={() => {
            if (isCode(p.text) || act) return;
            mirror.select(p.text, true);
            if (blockOf(p.text)) mirror.goTo(blockOf(p.text));
          }}>{p.text}</button
        >{:else}<span class={p.kind}>{p.text}</span>{/if}{/each}</pre>
  {#if beside}<pre class="now" aria-label={t("Wartości")}>{#each beside as line, i (i)}{#if i}{"\n"}{/if}{#each line as b, k (k)}{k ? "   " : ""}{b.name ? `${b.short} = ` : ""}{#if b.name}<FormatText value={b.value} type={b.type} name={b.name} {block} />{:else}{b.value}{/if}{/each}{/each}</pre>{/if}
</div>

<style>
  .code {
    display: flex;
    gap: 12px;
    font-family: var(--font-mono);
    font-size: 14px;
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
  .now {
    padding-left: 14px;
    border-left: 1px solid var(--border);
    color: var(--purple);
  }
  .word {
    color: var(--accent-text);
    font-weight: 600;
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
  .chosen {
    background: var(--s7-mark);
    color: var(--s7-mark-text);
    font-weight: 600;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }
  .link.chosen {
    background: var(--s7-mark);
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
