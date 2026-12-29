<script lang="ts">
  /** The pages for the printer. They stand beside the application, which is hidden on paper. */
  import { localeTag, t } from "../../../shared/i18n/index.svelte";
  import CodeText from "../../step7/text/CodeText.svelte";
  import GraphSvg from "../../step7/ladfbd/GraphSvg.svelte";
  import { labelOf, mirror } from "../mirror.svelte";
  import SequenceView from "../../step7/sequence/SequenceView.svelte";
  import type { MirrorItem, MirrorMember } from "../../../shared/types/mirror";

  let { items, face }: { items: MirrorItem[]; face: boolean } = $props();
  const outside = (node: HTMLElement) => {
    document.body.append(node);
    return { destroy: () => node.remove() };
  };
  const rows = (members: MirrorMember[], depth = 0): { m: MirrorMember; depth: number }[] =>
    members.flatMap((m) => [{ m, depth }, ...rows(m.members ?? [], depth + 1)]);
</script>

<div class="print-root" use:outside>
  {#if items.length > 1}
    <section class="contents">
      <h1>{mirror.index?.name}</h1>
      <p>{t("{0}, stan z {1}", mirror.index?.path, new Date(mirror.index?.readAt ?? 0).toLocaleString(localeTag()))}</p>
      <ol>{#each items as item (item.id)}<li>{labelOf(item)} {item.language} {mirror.tr(mirror.item(item.id)?.body?.title)}</li>{/each}</ol>
    </section>
  {/if}
  {#each items as item (item.id)}
    {@const body = mirror.item(item.id)?.body}
    <section class="block">
      <h1>{labelOf(item)} <small>{item.language}{item.group ? ` · ${item.group}` : ""}</small></h1>
      {#if body?.title}<p><strong>{mirror.tr(body.title)}</strong></p>{/if}
      {#if body?.comment}<p class="comment">{mirror.tr(body.comment)}</p>{/if}
      {#if face || item.class?.endsWith("DB")}
        {#each (body?.sections ?? []).filter((s) => s.members.length) as s (s.name)}
          <table>
            <thead><tr><th>{s.name === "None" ? t("Name") : s.name}</th><th>{t("Data type")}</th><th>{item.class?.endsWith("DB") ? t("Start value") : t("Default value")}</th><th>{t("Comment")}</th></tr></thead>
            <tbody>
              {#each rows(s.members) as { m, depth }, i (i)}<tr><td style:padding-left="{4 + depth * 12}px">{m.name}</td><td>{m.type}</td><td>{m.start ?? ""}</td><td>{mirror.tr(m.comment)}</td></tr>{/each}
            </tbody>
          </table>
        {/each}
      {/if}
      {#if body?.sequence}<SequenceView sequence={body.sequence} />{/if}
      {#each body?.networks ?? [] as net, i (i)}
        {#if net.graph?.parts.length || net.text}
          <div class="net" class:long={net.text !== undefined}>
            <h2>{t("Network {0}: {1}", i + 1, mirror.tr(net.title))}</h2>
            {#if net.comment}<p class="comment">{mirror.tr(net.comment)}</p>{/if}
            {#if net.graph}<GraphSvg scale={1} graph={net.graph} ladder={net.language.endsWith("LAD")} network={i + 1} />{:else}<CodeText text={net.text ?? ""} network={i + 1} />{/if}
          </div>
        {/if}
      {/each}
    </section>
  {/each}
</div>

<style>
  :global(.print-root) {
    display: none;
  }
  @media print {
    @page {
      margin: 12mm;
    }
    :global(html),
    :global(body) {
      height: auto !important;
      overflow: visible !important;
      background: #fff !important;
    }
    :global(body > *:not(.print-root)) {
      display: none !important;
    }
    .print-root {
      display: block;
      color: #000;
      font-size: 10px;
    }
    .block {
      break-before: page;
    }
    .block:first-child {
      break-before: auto;
    }
    .net:not(.long) {
      break-inside: avoid;
    }
    .print-root :global(svg) {
      max-width: 100%;
      height: auto;
      max-height: 250mm;
    }
  }
  h1 {
    margin: 0 0 6px;
    padding-bottom: 4px;
    border-bottom: 2px solid #000;
    font-size: 15px;
  }
  h2 {
    margin: 12px 0 4px;
    padding: 3px 6px;
    background: #e8ecef;
    font-size: 11px;
    break-after: avoid;
  }
  small {
    font-weight: 400;
  }
  .comment {
    margin: 3px 0;
    white-space: pre-wrap;
    color: #1d6b34;
  }
  table {
    width: 100%;
    margin: 6px 0;
    border-collapse: collapse;
  }
  th,
  td {
    padding: 2px 4px;
    border: 1px solid #b6bec4;
    text-align: left;
    vertical-align: top;
  }
  .contents ol {
    columns: 2;
  }
</style>
