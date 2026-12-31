<script lang="ts">
  /** One network of a block: its title, comment and language, and the editor for it. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import type { MenuItem } from "../../shared/components/menu";
  import { isMod, withMod } from "../../shared/lib/keys";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { MirrorItem, MirrorNet } from "../../shared/types/mirror";
  import { mirror } from "../mirror/mirror.svelte";
  import type { Desk } from "./desk/desk.svelte";
  import { drag, type Load } from "./desk/drag.svelte";
  import { toFbd, toLad } from "./ladfbd/convert";
  import NetworkEditor from "./ladfbd/NetworkEditor.svelte";
  import { emptyNet } from "./model/edit";
  import { netClip } from "./session/netClip.svelte";
  import type { Session } from "./session/session.svelte";
  import CodeEditor from "./text/CodeEditor.svelte";
  import type { Code } from "./text/codeText";
  import type { Scope } from "./model/operands";

  let { session, id, number, desk, scope, call, lit = false }: { session: Session; id: number; number: number; desk: Desk; scope: () => Scope; call: (item: MirrorItem, language: Code) => Promise<string> | string; /** Looked for just now. */ lit?: boolean } = $props();
  // A deleted network is asked once more before its frame goes away.
  let last: MirrorNet;
  const net = $derived.by(() => (last = session.net(id) ?? last));
  const at = $derived(session.nets.indexOf(id));
  const shut = $derived(session.shut.has(id));
  const text = $derived(net.text !== undefined);
  let telling = $state(false);

  function speak(language: string) {
    if (language === net.language) return;
    const blank = text ? !net.text?.trim() : !net.graph?.parts.length;
    if (blank) return session.change(id, { ...emptyNet(language), title: net.title, comment: net.comment, ...(language === "STL" || language === "SCL" ? { graph: undefined } : { text: undefined }) });
    const done = language === "FBD" ? toFbd(net.graph!) : toLad(net.graph!);
    if ("why" in done) return void (plc.problem = t("Sieć zostaje w {0}. {1}", net.language, done.why));
    session.change(id, { language, graph: done.graph });
  }
  const languages = $derived.by((): MenuItem[] => {
    const filled = text ? !!net.text?.trim() : !!net.graph?.parts.length;
    return ["LAD", "FBD", "STL"].map((l) => ({
      label: l,
      checked: l === net.language,
      disabled: filled && l !== net.language && (text || l === "STL"),
      title: filled && l === "STL" ? t("Tylko pustą sieć można zmienić na tekst") : undefined,
      run: () => speak(l),
    }));
  });
  function openMenu(e: MouseEvent, sections: MenuItem[][]) {
    e.preventDefault();
    e.stopPropagation();
    desk.menu = { x: e.clientX, y: e.clientY, label: t("Network {0}", number), sections: sections.map((items) => ({ items })) };
  }
  const fresh = () => emptyNet(net.language);
  const all = (): MenuItem[][] => [
    [
      { label: t("Wstaw network przed"), icon: "arrow-up", run: () => session.add([fresh()], session.nets[at - 1] ?? 0) },
      { label: t("Wstaw network za"), icon: "arrow-down", keys: withMod("R"), run: () => session.add([fresh()], id) },
    ],
    [
      { label: t("Kopiuj network"), icon: "copy", run: () => netClip.copy([net]) },
      { label: t("Wklej network za"), disabled: !netClip.has, run: () => session.add(netClip.paste(), id) },
      { label: t("Powiel network"), icon: "layers", run: () => session.add([structuredClone($state.snapshot(net) as MirrorNet)], id) },
    ],
    [
      { label: t("Przesuń wyżej"), disabled: !at, run: () => session.shift(id, at - 1) },
      { label: t("Przesuń niżej"), disabled: at === session.nets.length - 1, run: () => session.shift(id, at + 1) },
    ],
    [{ label: t("Usuń network"), icon: "trash", danger: true, run: () => session.drop(id) }],
  ];

  let over = $state<"" | "before" | "after">("");
  let el = $state<HTMLElement>();
  let goal: "" | "before" | "after" = "";
  const target = {
    over(load: Load, _x: number, y: number) {
      if (load.kind !== "network" || load.id === id) return false;
      const box = el!.getBoundingClientRect();
      goal = over = y < box.top + box.height / 2 ? "before" : "after";
      return true;
    },
    leave: () => (over = ""),
    drop(load: Load) {
      if (load.kind !== "network") return;
      const from = session.nets.indexOf(load.id);
      const to = at + (goal === "after" ? 1 : 0);
      session.shift(load.id, from < to ? to - 1 : to);
    },
  };
  /** What is chosen beside the networks goes into this one. */
  function here() {
    session.network = id;
    if (!text && desk.active !== `n${id}`) desk.point(`n${id}`, null);
  }
  function keys(e: KeyboardEvent) {
    if (!isMod(e) || e.key.toLowerCase() !== "r") return;
    e.preventDefault();
    e.stopPropagation();
    session.add([fresh()], id);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="net" class:lit class:active={session.network === id} class:before={over === "before"} class:after={over === "after"} id="edit-net-{id}" bind:this={el} use:drag.take={target} onkeydown={keys} onfocusin={here} onpointerdowncapture={here} aria-label={t("Network {0}", number)}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="head" oncontextmenu={(e) => openMenu(e, all())}>
    <button type="button" class="fold" aria-expanded={!shut} aria-label={shut ? t("Rozwiń network") : t("Zwiń network")} onclick={() => session.fold(id)}><span class:shut><Icon name="chevron-down" size={12} /></span></button>
    <strong class="grip" title={t("Przeciągnij, aby przenieść network")} onpointerdown={(e) => drag.press(e, { kind: "network", id }, t("Network {0}", number))}>{t("Network {0}:", number)}</strong>
    <input class="title" aria-label={t("Tytuł sieci")} placeholder={t("tytuł")} value={mirror.tr(net.title)} oninput={(e) => session.change(id, { title: e.currentTarget.value }, "title")} />
    <button type="button" class="tool" class:on={telling || !!net.comment} aria-label={t("Komentarz")} title={t("Komentarz")} onclick={() => (telling = !telling)}><Icon name="edit" size={16} /></button>
    <button type="button" class="chip" title={t("Zmień język sieci")} onclick={(e) => net.language !== "SCL" && openMenu(e, [languages])}>{net.language}</button>
    <button type="button" class="tool" aria-label={t("Dodaj network za")} title={t("Dodaj network za ({0})", withMod("R"))} onclick={() => session.add([fresh()], id)}><Icon name="plus" size={16} /></button>
    <button type="button" class="tool" aria-label={t("Usuń network")} title={t("Usuń network")} onclick={() => session.drop(id)}><Icon name="trash" size={16} /></button>
    <button type="button" class="tool" aria-label={t("Więcej")} title={t("Więcej")} onclick={(e) => openMenu(e, all())}><Icon name="more" size={16} /></button>
  </div>
  {#if !shut}
    {#if telling || net.comment}
      <textarea class="comment" rows={Math.min(8, mirror.tr(net.comment).split("\n").length)} aria-label={t("Komentarz")} placeholder={t("Komentarz")} value={mirror.tr(net.comment)} oninput={(e) => session.change(id, { comment: e.currentTarget.value }, "comment")}></textarea>
    {/if}
    <div class="canvas">
      {#if text}
        <CodeEditor text={net.text!} language={net.language} {scope} change={(text, kind) => session.change(id, { text }, kind)} undo={() => session.undo()} redo={() => session.redo()} {call} />
      {:else}
        {#if net.graph?.labels?.length}
          <input class="jump" aria-label={t("Etykieta skoku")} title={t("Etykieta, do której skacze JMP")} value={net.graph.labels.join(", ")} onchange={(e) => session.change(id, { graph: { ...net.graph!, labels: e.currentTarget.value.split(",").map((l) => l.trim()).filter(Boolean) } })} />
        {:else}
          <button type="button" class="label" title={t("Etykieta, do której skacze JMP")} onclick={() => session.change(id, { graph: { ...net.graph!, labels: [`L${number}`] } })}>{t("+ etykieta")}</button>
        {/if}
        <NetworkEditor sheet="n{id}" graph={net.graph ?? { parts: [], wires: [] }} ladder={net.language.endsWith("LAD")} {desk} zoom={session.zoom} change={(graph, kind) => session.change(id, { graph }, kind)} />
      {/if}
    </div>
  {/if}
</section>

<style>
  .net {
    position: relative;
    margin: 10px 12px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    /* A block can have a hundred networks: a change in one does not lay out the others. Never content-visibility: look.test.ts. */
    contain: content;
  }
  .net.active {
    border-color: var(--accent);
  }
  .net.lit {
    outline: 3px solid var(--s7-mark);
  }
  .net.before {
    box-shadow: inset 0 4px 0 var(--accent);
  }
  .net.after {
    box-shadow: inset 0 -4px 0 var(--accent);
  }
  .head {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 3px 8px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-card-2);
    font-size: 14px;
  }
  .grip {
    white-space: nowrap;
    cursor: grab;
    touch-action: none;
  }
  .title,
  .comment,
  .jump {
    min-width: 60px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text);
    font: inherit;
  }
  .title {
    flex: 1;
  }
  .title:hover,
  .title:focus,
  .comment:hover,
  .comment:focus,
  .jump:hover,
  .jump:focus {
    border-color: var(--border-strong);
    background: var(--bg-card);
  }
  .comment {
    display: block;
    width: calc(100% - 40px);
    margin: 6px 8px 0 28px;
    color: var(--green-text);
    font-size: 14px;
    resize: vertical;
  }
  .fold,
  .tool,
  .label {
    display: inline-grid;
    place-items: center;
    height: 26px;
    padding: 0 5px;
    border: 0;
    background: none;
    color: var(--text-muted);
    font: inherit;
    cursor: pointer;
  }
  .fold:hover,
  .tool:hover,
  .label:hover {
    background: var(--bg-hover);
    color: var(--text-strong);
  }
  .tool.on {
    color: var(--green-text);
  }
  .shut {
    display: inline-flex;
    transform: rotate(-90deg);
  }
  .chip {
    padding: 1px 9px;
    border: 0;
    border-radius: 999px;
    background: var(--bg-hover);
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .canvas {
    position: relative;
    padding: 10px 12px;
  }
  .label {
    position: absolute;
    top: 0;
    right: 4px;
    z-index: 1;
    font-size: 12px;
    opacity: 0;
  }
  .net:hover .label,
  .label:focus-visible {
    opacity: 1;
  }
  .jump {
    width: 160px;
    margin-bottom: 4px;
    font-family: var(--font-mono);
    font-weight: 600;
  }
</style>
