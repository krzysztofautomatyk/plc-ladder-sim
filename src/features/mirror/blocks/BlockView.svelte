<script lang="ts">
  import ModeSwitch from "../../../shared/components/ModeSwitch.svelte";
  import Button from "../../../shared/components/Button.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { tick, untrack } from "svelte";
  /** A block, data type or table of the imported project, in its own language. */
  import Icon from "../../../shared/components/Icon.svelte";
  import BlockEditor from "../../step7/BlockEditor.svelte";
  import { revertItem } from "../../step7/session/ask";
  import { sessions } from "../../step7/session/sessions.svelte";
  import { exportAi } from "../../export/exportAi.svelte";
  import TagsEditor from "../../step7/interface/TagsEditor.svelte";
  import CodeText from "../../step7/text/CodeText.svelte";
  import DbTree from "../data/DbTree.svelte";
  import GraphSvg from "../../step7/ladfbd/GraphSvg.svelte";
  import { kindOf, mirror, reasonOf } from "../mirror.svelte";
  import SequenceView from "../../step7/sequence/SequenceView.svelte";
  import { netOf } from "../../sim7/live";
  import { s7 } from "../../sim7/s7.svelte";
  import SimValue from "../../sim7/SimValue.svelte";
  import { meantNow, valueMenu } from "../../sim7/valueMenu.svelte";
  import { onTop, wish } from "../../step7/desk/desk.svelte";
  import { nameOf } from "../../step7/ladfbd/ladEdit";
  import type { MirrorNet, MirrorPart, MirrorTag } from "../../../shared/types/mirror";
  import UsesPanel from "./UsesPanel.svelte";

  let { id }: { id: number } = $props();
  const head = $derived(mirror.items.get(id));
  const body = $derived(mirror.item(id)?.body);
  $effect(() => void mirror.load(id));

  /** Brings a network into sight once the block is there, and lets it light up. */
  let lit = $state(0);
  $effect(() => {
    const goal = mirror.goal;
    if (!goal || goal.item !== id || !body || session) return;
    mirror.goal = null;
    lit = goal.network;
    if (closed[goal.network]) closed = { ...closed, [goal.network]: false };
    void tick().then(() => document.getElementById(`net-${id}-${goal.network}`)?.scrollIntoView({ block: "center" }));
    setTimeout(() => (lit = 0), 1800);
  });

  // -- writing: a block is open for it at once, and values are looked at while the CPU runs --------
  let watching = $state<boolean | null>(null);
  const draft = $derived(sessions.of(head));
  const watched = $derived(s7.on && (watching ?? (s7.running && !draft?.dirty)));
  const session = $derived(watched ? null : draft);
  $effect(() => {
    // Tags are read more than written: their table is opened for it by a button.
    if (head && body && head.kind !== "tags" && sessions.can(head)) untrack(() => sessions.open(head, body));
  });
  function reopen() {
    sessions.discard(head);
    if (head && body) sessions.open(head, body);
  }

  // A tag that was looked for is brought into sight.
  $effect(() => {
    const name = head?.kind === "tags" && mirror.selected.match(/^"(.+)"$/)?.[1];
    if (!name || !body) return;
    void tick().then(() => document.querySelector(`[data-tag="${CSS.escape(name)}"]`)?.scrollIntoView({ block: "center" }));
  });

  // -- the simulated CPU ----------------------------------------------------------
  const sim = $derived(s7.on);
  const runs = $derived(sim && head?.kind === "block" && ["OB", "FB", "FC"].includes(head.class ?? "") && !!body);
  const followed = $derived(runs && !session);
  // The editor asks for values too, and needs the instance that the block runs with.
  $effect(() => {
    if (!runs) return;
    const mine = id;
    void s7.look(mine);
    return () => s7.leave(mine);
  });
  /** A tag by its name, and a line of a watch table by what stands in it. */
  const simName = (tag: MirrorTag) => (tag.constant ? "" : head?.kind === "watch" ? tag.name : `"${tag.name}"`);
  $effect(() => {
    if (sim && body?.tags) return s7.want(body.tags.map(simName));
  });

  /** Back to writing, with the element chosen that was clicked. */
  function write(network: number, part: number) {
    if (!head) return;
    watching = false;
    sessions.open(head, body);
    if (network) wish.now = { network, part };
  }
  const act = $derived(
    followed
      ? (network: number) => (e: MouseEvent, part: MirrorPart, name: string) =>
          void valueMenu.act(e, { name, title: nameOf(part), edit: sessions.can(head) ? () => write(network, part.id) : undefined, uses: name ? () => mirror.select(name, true) : undefined })
      : null,
  );

  // The block that calls says what stands behind a parameter.
  $effect(() => {
    const caller = followed && s7.live.ways[s7.live.chosen]?.item;
    if (caller) void untrack(() => mirror.load(caller));
  });
  const held = (operand: string) => (followed ? s7.forceOf(meantNow(operand).name)?.value : undefined);

  let search = $state("");
  let field = $state<HTMLInputElement>();
  $effect(() => {
    if (!field) return;
    const go = () => field?.select();
    onTop.seek = go;
    return () => {
      if (onTop.seek === go) onTop.seek = null;
    };
  });
  let closed = $state<Record<number, boolean>>({});
  let zoom = $state(1);
  let faceOpen = $state<boolean | null>(null);
  const wanted = $derived(search.trim().toLowerCase());
  const code = $derived(!!body?.networks.length);
  const members = $derived((body?.sections ?? []).filter((s) => s.members.length));
  /** In a block with code the networks are what one came for. */
  const showFace = $derived(faceOpen ?? !code);

  function textOf(net: MirrorNet): string {
    const graph = net.graph?.parts.map((p) =>
      [p.name, p.instance, ...Object.values(p.reads ?? {}), ...Object.values(p.writes ?? {}).flat()].join("\n"),
    );
    return [net.title, net.comment, net.text, ...(graph ?? [])].join("\n").toLowerCase();
  }
  const nets = $derived(
    (body?.networks ?? []).map((net, i) => ({ net, number: i + 1 })).filter(({ net }) => net.graph || net.text !== undefined || !body?.sequence).filter(({ net }) => !wanted || textOf(net).includes(wanted)),
  );
  const fold = (all: boolean) => (closed = all ? Object.fromEntries((body?.networks ?? []).map((_, i) => [i + 1, true])) : {});
  const FACTS: Record<string, string> = $derived({
    InstanceOfName: t("Instancja bloku"),
    HeaderAuthor: t("Autor"),
    HeaderFamily: t("Rodzina"),
    HeaderVersion: t("Wersja"),
    MemoryLayout: t("Dostęp"),
    ArrayDataType: t("Typ elementów"),
    ArrayLimitUpperBound: t("Ostatni element"),
    SecondaryType: t("Zdarzenie"),
  });
  const LAYOUT: Record<string, string> = $derived({ Optimized: t("zoptymalizowany"), Standard: t("standardowy") });
  const facts = $derived(Object.entries(body?.facts ?? {}).filter(([k, v]) => k in FACTS && v !== "0.0.0.0"));
</script>

{#if !head}
  <p class="empty">{t("Tego obiektu nie ma w imporcie.")}</p>
{:else if session && head.kind === "tags"}
  <TagsEditor {head} {session} {reopen} done={() => sessions.discard(head)} />
{:else if session}
  {#key session}<BlockEditor {head} {session} watch={() => (watching = true)} {reopen} />{/key}
{:else}
  <div class="tia-page-header">
    <div>
      <h1>
        <span class="mark s7-{kindOf(head).toLowerCase()}"></span>{head.name}
        {#if head.kind === "block" || head.kind === "system"}<span class="number">[{kindOf(head)}{head.number}]</span>{/if}
        {#if head.language && head.language !== "DB"}<span class="chip">{head.language}</span>{/if}
        {#if head.edited}<span class="chip mine">{t("zmieniony w aplikacji")}</span>{/if}
      </h1>
      <p>
        {mirror.tr(body?.title)}
        {#each facts as [key, value], i (key)}{i || body?.title ? " · " : ""}{FACTS[key]}:
          {#if key === "InstanceOfName" && mirror.byName.has(value.toLowerCase())}<button type="button" class="link" onclick={() => mirror.goTo(value)}>{value}</button>{:else}{LAYOUT[value] ?? value}{/if}{/each}
      </p>
      {#if body?.comment}<p class="comment">{mirror.tr(body.comment)}</p>{/if}
    </div>
    {#if head.kind === "tags" && body}
      <div class="tia-actions">
        <Button kind="primary" onclick={() => ((watching = false), sessions.open(head, body))}><Icon name="edit" size={16} /> {t("Edytuj")}</Button>
        {#if head.edited}{@const back = revertItem(head)}<Button title={back.title} onclick={() => void back.run()}><Icon name={back.icon!} size={16} /> {back.label}</Button>{/if}
      </div>
    {/if}
    {#if head.kind === "block" || head.kind === "type"}
      <div class="tia-actions">
        {#if runs && sessions.can(head)}<ModeSwitch mode="simulation" setMode={(m) => m === "edit" && ((watching = false), sessions.open(head, body))} />
        {:else if sessions.can(head)}<Button kind="primary" disabled={!body && !head.error} onclick={() => ((watching = false), sessions.open(head, body))}><Icon name="edit" size={16} /> {head.error ? t("Napisz kod") : t("Edytuj")}</Button>{/if}
        <Button title={t("Ten blok z tym, czego używa, jako tekst dla ChatGPT, Claude, Gemini i innych")} onclick={() => exportAi.show(id)}><Icon name="download" size={16} /> {t("Dla AI…")}</Button>
        {#if head.edited}{@const back = revertItem(head)}<Button title={back.title} onclick={() => void back.run()}><Icon name={back.icon!} size={16} /> {back.label}</Button>{/if}
      </div>
    {/if}
    {#if code}
      <div class="tia-actions">
        <input type="search" placeholder={t("Szukaj w sieciach…")} aria-label={t("Szukaj w sieciach bloku")} bind:this={field} bind:value={search} />
        <Button onclick={() => fold(Object.keys(closed).length === 0)}>
          {Object.keys(closed).length ? t("Rozwiń wszystkie") : t("Zwiń wszystkie")}
        </Button>
        <Button aria-label={t("Pomniejsz")} onclick={() => (zoom = Math.max(0.5, zoom - 0.1))}>−</Button>
        <Button aria-label={t("Powiększ")} onclick={() => (zoom = Math.min(1.8, zoom + 0.1))}>+</Button>
      </div>
    {/if}
  </div>

  {#if head.error}
    <div class="refused">
      <Icon name="lock" size={16} />
      <div>
        <strong>{t("TIA Portal nie wydało zawartości tego bloku.")}</strong>
        <p title={head.error}>{reasonOf(head)}</p>
      </div>
    </div>
  {:else if head.kind === "system"}
    <p class="empty">{t("Blok systemowy: TIA Portal tworzy go samo i nie udostępnia zawartości.")}</p>
  {:else if !body}
    <p class="empty">{mirror.error || t("Wczytywanie…")}</p>
  {:else}
    {#if body.tags?.length || head.kind === "tags" || head.kind === "watch"}
      <div class="tia-table-wrap">
        <table class="tia-table">
          <thead><tr><th>{t("Name")}</th><th>{head.kind === "watch" ? t("Display format") : t("Data type")}</th><th>{t("Address")}</th>{#if sim}<th>{t("Wartość teraz")}</th>{/if}<th>{t("Comment")}</th></tr></thead>
          <tbody>
            {#each body.tags ?? [] as tag, i (i)}
              <tr class:chosen={mirror.selected === `"${tag.name}"`} data-tag={tag.name}>
                <td>{#if head.kind === "tags" && !tag.constant}<button type="button" class="tag" title={t("Zaznacz wszędzie")} onclick={() => mirror.select(`"${tag.name}"`)}>{tag.name}</button>{:else}{tag.name}{/if}{#if tag.constant}<span class="chip">{t("stała")}</span>{/if}</td><td>{tag.type}</td><td>{#if mirror.moduleAt(tag.address)}<button type="button" class="link" title={t("Pokaż moduł")} onclick={() => mirror.openModule(tag.address)}><code>{tag.address}</code></button>{:else}<code>{tag.address}</code>{/if}</td>{#if sim}<td><SimValue name={simName(tag)} /></td>{/if}<td>{mirror.tr(tag.comment)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
    {#if followed && draft?.dirty}
      <p class="behind" role="status">{t("Widzisz program, który wykonuje sterownik. Twoje zmiany czekają w trybie Edycja.")}</p>
    {/if}
    {#if followed}
      <div class="calls" role="status">
        {#if s7.live.ways.length}
          <label>
            {t("Podgląd wywołania")}
            <select value={s7.live.chosen} onchange={(e) => (s7.way = Number(e.currentTarget.value))}>
              {#each s7.live.ways as w, i (i)}<option value={i}>{w.caller ? t("{0}, sieć {1}", w.caller, w.network) : t("wywołuje CPU")}{w.instance ? ` · ${w.instance}` : ""}</option>{/each}
            </select>
          </label>
          <span>{t("Kliknij zmienną, aby ją przełączyć. Tę, którą zapisuje program, kliknięcie wymusza (F), a następne zwalnia. Prawy przycisk: więcej.")}</span>
          <span>{s7.live.ways.length > 1 ? t("{0} wywołań w programie{1}", s7.live.ways.length, s7.live.ways.length === 2000 ? t(", dalszych nie widać") : "") : ""}</span>
        {:else}<span>{s7.status?.state === "run" ? t("Program nie wywołuje teraz tego bloku.") : t("Uruchom symulację, aby zobaczyć wartości.")}</span>{/if}
      </div>
    {/if}
    {#if members.length}
      <div class="face">
        {#if code}
          <button type="button" class="face-head" aria-expanded={showFace} onclick={() => (faceOpen = !showFace)}>
            <span class:shut={!showFace}><Icon name="chevron-down" size={12} /></span> {t("Interfejs bloku")}
            <small>{members.map((s) => `${s.name} ${s.members.length}`).join(" · ")}</small>
          </button>
        {/if}
        {#if showFace}
          <DbTree
            sections={members}
            path={kindOf(head) === "DB" ? `"${head.name}".` : kindOf(head) === "UDT" ? "" : "#"}
            title={head.name}
            startLabel={head.class?.endsWith("DB") ? t("Start value") : t("Default value")}
          />
        {/if}
      </div>
    {/if}
    {#if body.sequence}<SequenceView sequence={body.sequence} nets={followed && s7.live.ways.length ? s7.nets : undefined} act={act?.(0)} />{/if}
    {#each nets as { net, number } (number)}
      <section class="net" class:lit={lit === number} id="net-{id}-{number}">
        <button type="button" class="net-head" aria-expanded={!closed[number]} onclick={() => (closed = { ...closed, [number]: !closed[number] })}>
          <span class:shut={closed[number]}><Icon name="chevron-down" size={12} /></span>
          <strong>{t("Network {0}:", number)}</strong>
          <span class="net-title">{mirror.tr(net.title)}</span>
          <span class="chip">{net.language}</span>
        </button>
        {#if !closed[number]}
          {#if net.comment}<p class="net-comment">{mirror.tr(net.comment)}</p>{/if}
          <div class="canvas" style:zoom>
            {#if net.graph}
              {#each net.graph.labels ?? [] as label (label)}<p class="label">{label}:</p>{/each}
              {#if net.graph.parts.length}<GraphSvg graph={net.graph} ladder={net.language.endsWith("LAD")} marked={wanted} network={number} live={followed && s7.live.ways.length ? netOf(s7.nets, number).pins : undefined} act={act?.(number)} {held} />{/if}
            {:else if net.text !== undefined}<CodeText text={net.text} language={net.language} network={number} live={followed && s7.live.ways.length ? netOf(s7.nets, number).lines : undefined} act={followed ? (e, name) => void valueMenu.act(e, { name, edit: sessions.can(head) ? () => write(0, 0) : undefined, uses: () => mirror.select(name, true) }) : undefined} />
            {:else if !body.sequence}<p class="blank">{t("Pusta sieć")}</p>{/if}
          </div>
        {/if}
      </section>
    {/each}
    {#if code && !nets.length}<p class="empty">{t("Żadna sieć nie zawiera „{0}”.", search)}</p>{/if}
    {#if !code && !members.length && !body.tags?.length && head.kind !== "tags" && head.kind !== "watch"}<p class="empty">{t("Ten blok jest pusty.")}</p>{/if}
  {/if}
{/if}

<UsesPanel />

<style>
  .mark {
    display: inline-block;
    width: 12px;
    height: 12px;
    margin-right: 6px;
    background: currentColor;
  }
  .lit {
    outline: 3px solid var(--s7-mark);
  }
  .chosen td {
    background: var(--s7-mark);
    color: var(--s7-mark-text);
  }
  .tag {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .tag:hover {
    text-decoration: underline;
  }
  .number {
    font-family: var(--font-mono);
    font-weight: 400;
    color: var(--text-muted);
  }
  .chip {
    margin-left: 6px;
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    background: var(--bg-hover);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .mine {
    background: var(--accent);
    color: var(--cds-text-on-color);
  }
  .comment,
  .net-comment {
    white-space: pre-wrap;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    cursor: pointer;
  }
  input {
    width: 190px;
  }
  .net,
  .face {
    margin: 12px 16px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  .net {
    overflow: hidden;
  }
  /* A block can have a hundred networks: a change in one does not lay out the others. Never content-visibility: look.test.ts. */
  .net {
    contain: content;
  }
  .behind {
    margin: 10px 16px 0;
    color: var(--amber-text);
    font-size: 14px;
  }
  .calls {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    margin: 10px 16px 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .calls label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .calls select {
    max-width: 560px;
  }
  .net-head,
  .face-head {
    display: flex;
    gap: 8px;
    align-items: center;
    width: 100%;
    padding: 7px 12px;
    border: 0;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-card-2);
    color: inherit;
    font: inherit;
    font-size: 14px;
    text-align: left;
    cursor: pointer;
  }
  .net-title {
    flex: 1;
  }
  .face-head small {
    color: var(--text-muted);
  }
  .shut {
    transform: rotate(-90deg);
  }
  .net-head span:first-child,
  .face-head span:first-child {
    display: inline-flex;
  }
  .net-comment {
    margin: 0;
    padding: 8px 12px 0 32px;
    color: var(--green-text);
    font-size: 14px;
  }
  .canvas {
    padding: 14px;
    overflow-x: auto;
  }
  .label {
    margin: 0 0 8px;
    font-family: var(--font-mono);
    font-weight: 600;
  }
  .blank {
    margin: 0;
    color: var(--text-faint);
  }
  .empty {
    padding: 14px 16px;
    color: var(--text-muted);
  }
  .refused {
    display: flex;
    gap: 12px;
    margin: 14px 16px;
    padding: 12px 14px;
    border: 1px solid var(--amber);
    background: var(--amber-soft);
  }
  .refused p {
    margin: 4px 0 0;
    white-space: pre-wrap;
  }
</style>
