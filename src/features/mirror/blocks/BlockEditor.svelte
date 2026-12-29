<script lang="ts">
  /** Changes a block of the import: its interface, its networks, its sequence. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { api } from "../../../shared/ipc/api";
  import { plc } from "../../../shared/stores/plc.svelte";
  import CodeEditor from "./CodeEditor.svelte";
  import { emptyNet, hasSource, moveNet, sourceOf } from "./edit";
  import { editor } from "./editor.svelte";
  import GraphEditor from "./GraphEditor.svelte";
  import MemberEditor from "./MemberEditor.svelte";
  import { kindOf, mirror } from "../mirror.svelte";
  import { quoted } from "../data/dbTree";
  import SequenceEditor from "./SequenceEditor.svelte";
  import type { MirrorItem, MirrorNet } from "../../../shared/types/mirror";

  let { head }: { head: MirrorItem } = $props();
  const body = $derived(editor.body!);
  const code = $derived(["OB", "FB", "FC"].includes(head.class ?? ""));
  let faceOpen = $state<boolean | null>(null);
  const LANGUAGES = ["FBD", "LAD", "STL", "SCL"];
  /** SCL blocks have only SCL; the others can mix. */
  const usual = $derived(head.language?.replace("F_", "") === "GRAPH" ? "FBD" : (head.language?.replace("F_", "") ?? "FBD"));

  const names = $derived.by(() => {
    const own = body.sections.flatMap((s) => (s.name === "Return" ? [] : s.members.map((m) => `#${quoted(m.name)}`)));
    const tags = mirror.tagNames.map((n) => `"${n}"`);
    const data = [...mirror.byName.values()].filter((i) => i.class?.endsWith("DB")).map((i) => `"${i.name}"`);
    return [...own, ...tags, ...data];
  });
  const net = (at: number, more: Partial<MirrorNet>, kind = "") => editor.set({ ...body, networks: body.networks.map((n, i) => (i === at ? { ...n, ...more } : n)) }, kind);
  const nets = (networks: MirrorNet[]) => editor.set({ ...body, networks });
  const plain = $derived(body.networks.map((n, i) => ({ n, i })).filter(({ n }) => n.graph || n.text !== undefined || !body.sequence));

  async function source() {
    const { name, text } = sourceOf(head, body);
    const res = await api.saveTextFile(name, text);
    plc.message = res.ok ? t("Źródło zapisane: {0}. W TIA Portal: External source files → Add new external file, potem Generate blocks from source.", name) : t("Nie zapisano źródła: {0}", res.error);
  }
  function key(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey)) return;
    const k = e.key.toLowerCase();
    if (k === "z" && !e.shiftKey) editor.undo();
    else if (k === "y" || (k === "z" && e.shiftKey)) editor.redo();
    else if (k === "s") void editor.apply();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<datalist id="names">{#each names.slice(0, 3000) as n (n)}<option value={n}></option>{/each}</datalist>
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div onkeydown={key}>
  <div class="bar">
    <strong>{t("Edycja {0} [{1}{2}]", head.name, kindOf(head), head.number || "")}</strong>
    <button type="button" class="tia-btn tia-btn-primary" disabled={editor.busy || !editor.dirty} onclick={() => void editor.apply()}><Icon name="check" size={13} /> {editor.busy ? t("Zapisywanie…") : t("Zastosuj")}</button>
    <button type="button" class="tia-btn" disabled={!editor.dirty} onclick={() => editor.undo()}><Icon name="undo" size={13} /> {t("Cofnij")}</button>
    <button type="button" class="tia-btn" disabled={!editor.canRedo} onclick={() => editor.redo()}><Icon name="redo" size={13} /> {t("Ponów")}</button>
    <button type="button" class="tia-btn" onclick={() => editor.close()}>{editor.dirty ? t("Porzuć zmiany") : t("Zamknij edycję")}</button>
    {#if hasSource(head, body)}<button type="button" class="tia-btn" title={t("Plik, który TIA Portal wczyta jako External source")} onclick={source}><Icon name="download" size={13} /> {t("Źródło dla TIA…")}</button>{/if}
    <span>{t("Zmiany są w aplikacji i w symulatorze. Projekt w TIA Portal pozostaje bez zmian.")}</span>
  </div>
  {#if editor.notes.length}
    <div class="notes" role="alert">
      <b>{t("Symulator nie rozumie {0} miejsc:", editor.notes.length)}</b>
      <ul>{#each editor.notes.slice(0, 20) as n, i (i)}<li>{n.network ? t("Sieć {0}: ", n.network) : ""}<code>{n.text}</code></li>{/each}</ul>
    </div>
  {/if}

  {#if body.sections.length || !code}
    {@const open = faceOpen ?? !code}
    <div class="face">
      {#if code}<button type="button" class="fold" aria-expanded={open} onclick={() => (faceOpen = !open)}>{t("{0} Interfejs bloku", open ? "▾" : "▸")} <small>{body.sections.map((s) => `${s.name} ${s.members.length}`).join(" · ")}</small></button>{/if}
      {#if open}<MemberEditor {body} change={(b, k) => editor.set(b, k)} />{/if}
    </div>
  {/if}
  {#if body.sequence}<SequenceEditor {body} {names} change={(b, k) => editor.set(b, k)} />{/if}
  {#if code}
    {#each plain as { n, i }, at (i)}
      <section class="net">
        <div class="net-head">
          <strong>{t("Network {0}:", at + 1)}</strong>
          <input aria-label={t("Tytuł sieci")} value={mirror.tr(n.title)} onchange={(e) => net(i, { title: e.currentTarget.value })} />
          {#if n.graph}
            <input class="jump" aria-label={t("Etykieta skoku")} title={t("Etykieta, do której skacze JMP")} placeholder={t("etykieta")} value={n.graph.labels?.join(", ") ?? ""} onchange={(e) => net(i, { graph: { ...n.graph!, labels: e.currentTarget.value.split(",").map((l) => l.trim()).filter(Boolean) } })} />
          {/if}
          <span class="chip">{n.language}</span>
          <button type="button" class="tia-btn" aria-label={t("Sieć wyżej")} disabled={!i} onclick={() => nets(moveNet(body.networks, i, -1))}><Icon name="arrow-up" size={12} /></button>
          <button type="button" class="tia-btn" aria-label={t("Sieć niżej")} disabled={i === body.networks.length - 1} onclick={() => nets(moveNet(body.networks, i, 1))}><Icon name="arrow-down" size={12} /></button>
          <button type="button" class="tia-btn" aria-label={t("Usuń sieć")} onclick={() => nets(body.networks.filter((_, k) => k !== i))}><Icon name="trash" size={12} /></button>
        </div>
        <div class="canvas">
          {#if n.text !== undefined}<CodeEditor text={n.text} {names} change={(text) => net(i, { text }, `t${i}`)} />
          {:else}<GraphEditor graph={n.graph ?? { parts: [], wires: [] }} ladder={n.language.endsWith("LAD")} {names} change={(graph, k) => net(i, { graph }, k)} />{/if}
        </div>
      </section>
    {/each}
    {#if !body.sequence}
      <p class="more">
        {t("Dodaj sieć:")}
        {#each usual === "SCL" ? ["SCL"] : LANGUAGES as l (l)}<button type="button" class="tia-btn" class:tia-btn-primary={l === usual} onclick={() => nets([...body.networks, emptyNet(l)])}>+ {l}</button>{/each}
      </p>
    {/if}
  {/if}
</div>

<style>
  .bar {
    position: sticky;
    top: 0;
    z-index: 6;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    padding: 8px 16px;
    border-bottom: 2px solid var(--accent);
    background: var(--bg-card);
    font-size: 12px;
  }
  .bar span {
    color: var(--text-muted);
  }
  .notes {
    margin: 10px 16px;
    padding: 8px 12px;
    border: 1px solid var(--amber);
    border-radius: 6px;
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 12px;
  }
  .face,
  .net {
    margin: 12px 16px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-card);
  }
  .fold {
    width: 100%;
    padding: 7px 12px;
    border: 0;
    background: var(--bg-card-2);
    color: inherit;
    font: inherit;
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }
  .fold small {
    color: var(--text-muted);
  }
  .net-head {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 6px 12px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-card-2);
    font-size: 12px;
  }
  .net-head strong {
    white-space: nowrap;
  }
  .net-head input {
    flex: 1;
    min-width: 60px;
  }
  .net-head .jump {
    flex: 0 1 90px;
  }
  .chip {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--bg-hover);
    color: var(--text-muted);
  }
  .canvas {
    padding: 14px;
  }
  .more {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 0 16px 24px;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
