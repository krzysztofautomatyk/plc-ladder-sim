<script lang="ts">
  /** The page of a block: its interface, its networks or its sequence, and the instructions beside them. */
  import { tick, untrack } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import ModeSwitch from "../../shared/components/ModeSwitch.svelte";
  import type { MenuItem } from "../../shared/components/menu";
  import { t } from "../../shared/i18n/index.svelte";
  import { api } from "../../shared/ipc/api";
  import { scrollerOf } from "../../shared/lib/scroller";
  import { keymap } from "../../shared/stores/keymap.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { MirrorItem, MirrorNet } from "../../shared/types/mirror";
  import { exportAi } from "../export/exportAi.svelte";
  import { kindOf, mirror } from "../mirror/mirror.svelte";
  import { s7 } from "../sim7/s7.svelte";
  import { reasonText } from "../sim7/words";
  import BoxPicker from "./desk/BoxPicker.svelte";
  import { Desk, onTop, wish } from "./desk/desk.svelte";
  import { drag, type Load } from "./desk/drag.svelte";
  import Favorites from "./desk/Favorites.svelte";
  import { Names } from "./desk/names.svelte";
  import OperandField from "./desk/OperandField.svelte";
  import MemberEditor from "./interface/MemberEditor.svelte";
  import { callPart, emptyNet, hasSource, sourceOf } from "./model/edit";
  import NetworkFrame from "./NetworkFrame.svelte";
  import SequenceEditor from "./sequence/SequenceEditor.svelte";
  import type { Session } from "./session/session.svelte";
  import { askDiscard, revertItem } from "./session/ask";
  import { updateCallers } from "./session/callers";
  import { draftSides, review } from "./session/review.svelte";
  import { sessions } from "./session/sessions.svelte";
  import { callText } from "./text/callText";
  import CodeEditor from "./text/CodeEditor.svelte";
  import type { Code } from "./text/codeText";

  let { head, session, watch, reopen }: { head: MirrorItem; session: Session; /** Shows the values of the simulated CPU instead. */ watch: () => void; /** Begins again with the block of the project. */ reopen: () => void } = $props();
  const body = $derived(session.body);
  const code = $derived(["OB", "FB", "FC"].includes(head.class ?? ""));
  const language = $derived((head.language ?? "").replace("F_", ""));
  /** SCL has no networks: the block is one text. */
  const whole = $derived(language === "SCL" && body.networks.length === 1 && body.networks[0]!.text !== undefined);
  const shown = $derived(session.nets.map((id, at) => ({ id, net: body.networks[at]! })).filter(({ net }) => net.graph || net.text !== undefined || !body.sequence));
  const graphs = $derived(!!body.sequence || shown.some(({ net }) => net.graph));

  const names = new Names(() => session);
  // The networks and the interface change under one key, so that they are one step back.
  const desk: Desk = new Desk(names.scope, (part, kind) => names.instance(part, `${kind}${desk.active.startsWith("n") ? desk.active.slice(1) : desk.active}`));
  const ladder = $derived.by(() => {
    void desk.active;
    return desk.sheet()?.ladder() ?? !language.endsWith("FBD");
  });
  $effect(() => {
    onTop.desk = desk;
    return () => {
      if (onTop.desk === desk) onTop.desk = null;
    };
  });
  // The list of instructions stands in the panel at the right side of the window.
  $effect(() => {
    if (!graphs) return;
    const card = { desk, own: head.name, get ladder() { return ladder; } };
    onTop.card = card;
    return () => {
      if (onTop.card === card) onTop.card = null;
    };
  });
  // Asked for in the view of the values: that element, ready to be changed.
  $effect(() => {
    const { now } = wish;
    if (!now) return;
    wish.now = null;
    void tick().then(() => {
      const id = session.nets[now.network - 1];
      const sheet = desk.sheet(`n${id}`);
      document.getElementById(`edit-net-${id}`)?.scrollIntoView({ block: "center" });
      if (!sheet) return;
      desk.choose(sheet.key, [now.part]);
      sheet.focus();
    });
  });
  // A new network, or one that was clicked, takes what comes next.
  $effect(() => {
    const id = session.network;
    if (id && session.net(id)?.graph) untrack(() => desk.active !== `n${id}` && desk.point(`n${id}`, null));
  });

  let root = $state<HTMLDivElement>();
  $effect(() => {
    const page = scrollerOf(root);
    const mine = untrack(() => session);
    void tick().then(() => page.scrollTo(0, mine.scroll));
    const keep = () => (mine.scroll = page.scrollTop);
    page.addEventListener("scroll", keep, { passive: true });
    return () => page.removeEventListener("scroll", keep);
  });

  // -- networks ------------------------------------------------------------------
  const usual = $derived(shown.at(-1)?.net.language ?? (["LAD", "FBD", "STL"].includes(language) ? language : "LAD"));
  async function addNet(speech = usual, behind: number | null = null) {
    const id = session.add([emptyNet(speech)], behind);
    await tick();
    const el = document.getElementById(`edit-net-${id}`);
    el?.scrollIntoView({ block: "nearest" });
    el?.querySelector<HTMLElement>("[data-net], textarea:not(.comment)")?.focus({ preventScroll: true });
    return id;
  }
  // Menu and shortcut: behind the network that is worked in, as TIA Portal does it.
  $effect(() => {
    if (!code || whole || body.sequence) return;
    const add = () => {
      const net = session.net(session.network);
      void addNet(net?.language, net ? session.network : null);
    };
    onTop.addNet = add;
    return () => {
      if (onTop.addNet === add) onTop.addNet = null;
    };
  });
  let goal = $state(false);
  const below = {
    over: (load: Load) => (goal = load.kind === "instruction" || load.kind === "block" || load.kind === "network"),
    leave: () => (goal = false),
    async drop(load: Load) {
      if (load.kind === "network") return session.shift(load.id, session.nets.length - 1);
      const id = await addNet(["STL", "SCL"].includes(usual) ? "LAD" : usual);
      const sheet = desk.sheet(`n${id}`);
      if (!sheet) return;
      if (load.kind === "instruction") return void desk.insert(load.what, null, sheet.key);
      if (load.kind !== "block") return;
      await mirror.load(load.id);
      const item = mirror.item(load.id);
      if (item) void desk.put(sheet, callPart(sheet.graph(), item));
    },
  };
  const call = async (item: MirrorItem, speech: Code) => {
    await mirror.load(item.id);
    const full = mirror.item(item.id) ?? item;
    const part = callPart({ parts: [], wires: [] }, full);
    return callText(full, part.call === "FB" ? await names.instance(part, "") : "", speech);
  };

  // -- finding -------------------------------------------------------------------
  let lit = $state(0);
  async function show(id: number | undefined) {
    if (!id) return;
    if (session.shut.has(id)) session.fold(id);
    lit = id;
    await tick();
    document.getElementById(`edit-net-${id}`)?.scrollIntoView({ block: "center" });
    setTimeout(() => (lit = 0), 1800);
  }
  $effect(() => {
    const place = mirror.goal;
    if (!place || place.item !== head.id) return;
    mirror.goal = null;
    void show(untrack(() => session.nets[place.network - 1]));
  });
  const textOf = (net: MirrorNet) =>
    [net.title, net.comment, net.text, ...(net.graph?.parts.flatMap((p) => [p.name, p.instance, ...Object.values(p.reads ?? {}), ...Object.values(p.writes ?? {}).flat()]) ?? [])].join("\n").toLowerCase();
  let search = $state("");
  /** The search of a narrow bar shows only when it is asked for. */
  let seeking = $state(false);
  let width = $state(1000);
  let foundAt = -1;
  const hits = $derived(search.trim() ? shown.filter(({ net }) => textOf(net).includes(search.trim().toLowerCase())) : []);
  let field = $state<HTMLInputElement>();
  $effect(() => {
    if (shown.length < 2) return;
    const go = () => ((seeking = true), void tick().then(() => field?.select()));
    onTop.seek = go;
    return () => {
      if (onTop.seek === go) onTop.seek = null;
    };
  });
  function seek(by: 1 | -1) {
    if (!hits.length) return;
    foundAt = (foundAt + by + hits.length) % hits.length;
    void show(hits[foundAt]!.id);
  }

  // -- the block -----------------------------------------------------------------
  async function source() {
    const { name, text } = sourceOf(head, body);
    const res = await api.saveTextFile(name, text);
    plc.tell(res.ok ? t("Źródło zapisane: {0}. W TIA Portal: External source files → Add new external file, potem Generate blocks from source.", name) : t("Nie zapisano źródła: {0}", res.error), !res.ok);
  }
  /** What „Apply” would change, and the way to do it at once. */
  async function changes() {
    if (await review.show({ name: head.name, title: t("Zmiany w bloku „{0}”", head.name), ...(await draftSides(head)), confirm: { label: t("Zastosuj") } })) void sessions.apply(session);
  }
  const callers = $derived(new Set((mirror.callers.get(head.id) ?? []).map((c) => c.from)).size);
  function more(e: MouseEvent) {
    const at = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const shut = shown.every(({ id }) => session.shut.has(id));
    const items: MenuItem[] = [
      { label: shut ? t("Rozwiń wszystkie") : t("Zwiń wszystkie"), disabled: !shown.length, run: () => (session.shut = new Set(shut ? [] : shown.map(({ id }) => id))) },
    ];
    const work: MenuItem[] = [
      { label: t("Pokaż zmiany…"), icon: "search", disabled: !session.dirty, title: t("Blok przed zmianami i po nich, zanim go zastosujesz"), run: changes },
      { label: t("Zaktualizuj wywołania…"), icon: "swap", disabled: !callers || !["FB", "FC"].includes(head.class ?? ""), title: callers ? t("Dopasowuje wywołania w innych blokach do interfejsu tego bloku") : t("Nic nie wywołuje tego bloku"), run: () => updateCallers(head, session) },
    ];
    const out: MenuItem[] = [
      { label: t("Wyślij do TIA…"), icon: "upload", disabled: head.kind !== "block" || !(head.edited || session.dirty), title: t("Zapisuje ten blok w projekcie otwartym w TIA Portal; najpierw plan zmian"), run: () => void import("../tia/blocks.svelte").then(({ blocks }) => blocks.open(head.name)) },
      { label: t("Źródło dla TIA…"), icon: "download", disabled: !hasSource(head, body), title: t("Plik, który TIA Portal wczyta jako External source"), run: source },
      { label: t("Dla AI…"), icon: "download", title: t("Ten blok z tym, czego używa, jako tekst dla ChatGPT, Claude, Gemini i innych"), run: () => exportAi.show(head.id) },
    ];
    const back: MenuItem[] = [
      { label: t("Porzuć zmiany"), icon: "undo", disabled: !session.dirty, run: async () => (await askDiscard(session)) && reopen() },
      revertItem(head),
    ];
    const zoom = (by: number) => (session.zoom = Math.min(1.8, Math.max(0.5, session.zoom + by)));
    const view: MenuItem[] = [
      ...(graphs ? [{ label: t("Powiększ"), icon: "plus" as const, run: () => zoom(0.1) }, { label: t("Pomniejsz"), icon: "minus" as const, run: () => zoom(-0.1) }] : []),
      ...(shown.length > 1 && width < 900 ? [{ label: t("Szukaj w sieciach…"), icon: "search" as const, checked: seeking, run: () => (seeking = !seeking) }] : []),
    ];
    desk.menu = { x: at.left, y: at.bottom, label: t("Więcej"), sections: [{ items: view }, { items }, { items: work }, { items: out }, { items: back }] };
  }
  function key(e: KeyboardEvent) {
    const pressed = keymap.pressed(e);
    if (pressed === "undo") session.undo();
    else if (pressed === "redo") session.redo();
    else if (pressed === "apply") void sessions.apply(session);
    else if (pressed === "network" && onTop.addNet) onTop.addNet();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="page" onkeydown={key} bind:this={root}>
  <div class="bar" class:narrow={width < 900} bind:clientWidth={width}>
    <Button kind="primary" aria-label={t("Zastosuj")} disabled={sessions.busy || !session.dirty} title={t("Zapisuje blok w projekcie i wgrywa go do symulatora ({0})", keymap.hint("apply"))} onclick={() => void sessions.apply(session)}><Icon name="check" size={16} />{#if width >= 700} {sessions.busy ? t("Zapisywanie…") : t("Zastosuj")}{/if}</Button>
    {#if sessions.dirty.length > 1}<Button disabled={sessions.busy} title={t("Stosuje razem, jako jedną zmianę: {0}", sessions.dirty.map((s) => s.name).join(", "))} onclick={() => void sessions.applyAll()}>{t("Wszystkie ({0})", sessions.dirty.length)}</Button>{/if}
    <Button aria-label={t("Cofnij")} title={t("Cofnij")} disabled={!session.canUndo} onclick={() => session.undo()}><Icon name="undo" size={16} /></Button>
    <Button aria-label={t("Ponów")} title={t("Ponów")} disabled={!session.canRedo} onclick={() => session.redo()}><Icon name="redo" size={16} /></Button>
    {#if graphs}<span class="gap"></span><Favorites {desk} {ladder} short={width < 900} />{/if}
    <span class="rest"></span>
    {#if shown.length > 1 && (width >= 900 || seeking)}
      <label class="seek"><Icon name="search" size={16} /><input type="search" placeholder={t("Szukaj w sieciach…")} aria-label={t("Szukaj w sieciach bloku")} bind:this={field} bind:value={search} oninput={() => (foundAt = -1)} onkeydown={(e) => e.key === "Enter" && (e.preventDefault(), seek(e.shiftKey ? -1 : 1))} /><small>{search.trim() ? hits.length : ""}</small></label>
    {/if}
    {#if graphs}<Button title={t("Pokazuje albo chowa listę instrukcji po prawej")} aria-label={t("Instrukcje")} onclick={() => onTop.toggleCard()}><Icon name="grid" size={16} /></Button>{/if}
    {#if s7.on && code}<ModeSwitch mode="edit" setMode={(m) => m === "simulation" && watch()} short={width < 700} />{/if}
    <Button aria-label={t("Więcej")} title={t("Więcej")} onclick={more}><Icon name="more" size={16} /></Button>
  </div>

  <div class="work">
    <div class="sheets">
      {#if session.refused.length && session.dirty}
        <div class="notes refused" role="alert">
          <b>{t("Nie zastosowano. Sterownik działa na poprzedniej wersji.")}</b>
          <ul>
            {#each session.refused.slice(0, 20) as r, i (i)}
              <li>{#if r.item === head.id && r.network}<button type="button" onclick={() => void show(session.nets[r.network - 1])}>{t("Network {0}:", r.network)}</button>{:else if r.block}{r.block}{#if r.network}, {t("Network {0}:", r.network)}{:else}:{/if}{/if} {reasonText(r)}</li>
            {/each}
          </ul>
          <Button disabled={sessions.busy} title={t("Zapisuje blok mimo to; program zaczyna od wartości początkowych")} onclick={() => void (session.together ? sessions.applyAll(true) : sessions.apply(session, true))}>{t("Zapisz i wczytaj od nowa")}</Button>
        </div>
      {:else if s7.on && s7.online}
        <p class="online" class:behind={session.dirty} role="status">{session.dirty ? t("Sterownik wykonuje starszą wersję bloku. Zastosuj wgrywa zmiany bez zatrzymania, jeżeli przejdą próbę na kopii.") : t("Online: sterownik wykonuje ten blok.")}</p>
      {/if}
      {#if session.newFace && callers}
        <div class="notes" role="status">
          <b>{t("Interfejs bloku się zmienił, a wywołuje go bloków: {0}.", callers)}</b>
          <Button disabled={sessions.busy} onclick={() => void updateCallers(head, session)}>{t("Zaktualizuj wywołania…")}</Button>
        </div>
      {/if}
      {#if session.notes.length}
        <div class="notes" role="alert">
          <b>{t("Symulator nie rozumie {0} miejsc:", session.notes.length)}</b>
          <ul>
            {#each session.notes.slice(0, 20) as n, i (i)}
              <li>{#if n.network}<button type="button" onclick={() => void show(session.nets[n.network - 1])}>{t("Network {0}:", n.network)}</button>{/if} <code>{n.text}</code></li>
            {/each}
          </ul>
        </div>
      {/if}

      {#if body.sections.length || !code}
        {@const open = session.faceOpen || !code}
        <div class="face">
          {#if code}
            <button type="button" class="fold" aria-expanded={open} onclick={() => (session.faceOpen = !open)}>
              <span class:shut={!open}><Icon name="chevron-down" size={12} /></span> {t("Interfejs bloku")}
              <small>{body.sections.map((s) => `${s.name} ${s.members.length}`).join(" · ")}</small>
            </button>
          {/if}
          {#if open}<MemberEditor {session} kind={kindOf(head)} name={head.name} />{/if}
        </div>
      {/if}

      {#if body.sequence}<SequenceEditor {session} {desk} />{/if}
      {#if whole}
        {@const id = session.nets[0]!}
        <section class="net" id="edit-net-{id}" class:lit={lit === id}>
          <CodeEditor text={body.networks[0]!.text!} {language} scope={names.scope} change={(text, kind) => session.change(id, { text }, kind)} undo={() => session.undo()} redo={() => session.redo()} {call} />
        </section>
      {:else if code}
        {#each shown as { id }, at (id)}<NetworkFrame {session} {id} number={at + 1} {desk} scope={names.scope} {call} lit={lit === id} />{/each}
        {#if !body.sequence}
          <div class="add" class:goal use:drag.take={below}>
            <button type="button" class="new" onclick={() => void addNet()}><Icon name="plus" size={16} /> {t("Dodaj nowy network")}</button>
            {#each ["LAD", "FBD", "STL", "SCL"] as l (l)}<button type="button" class:usual={l === usual} title={t("Dodaj nowy network w {0}", l)} onclick={() => void addNet(l)}>{l}</button>{/each}
          </div>
        {/if}
      {/if}
    </div>
  </div>
</div>

{#if desk.entry}{#key desk.entry}<OperandField {desk} entry={desk.entry} />{/key}{/if}
{#if desk.picker}<BoxPicker {desk} />{/if}
{#if desk.menu}<ContextMenu {...desk.menu} onClose={() => (desk.menu = null)} />{/if}
{#if drag.load}<div class="ghost" class:no={!drag.allowed} style:left="{drag.x + 14}px" style:top="{drag.y + 12}px">{drag.label}</div>{/if}

<style>
  .bar {
    position: sticky;
    top: var(--top-bar, 0px);
    z-index: 6;
    display: flex;
    flex-wrap: wrap;
    gap: 4px 6px;
    align-items: center;
    padding: 5px 12px;
    border-bottom: 1px solid var(--border-strong);
    background: var(--bg-card);
    font-size: 14px;
  }
  .bar.narrow {
    gap: 4px;
    padding: 5px 8px;
  }
  .gap {
    width: 1px;
    height: 22px;
    background: var(--border);
  }
  .rest {
    flex: 1;
  }
  .seek {
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .seek input {
    width: 150px;
  }
  .page {
    container-type: inline-size;
  }
  .work {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  .sheets {
    padding-bottom: 40vh;
  }
  .notes {
    margin: 10px 12px;
    padding: 8px 12px;
    border: 1px solid var(--amber);
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 12px;
  }
  .notes.refused {
    border-color: var(--red);
    background: var(--red-soft);
    color: var(--red-text);
  }
  .online {
    margin: 8px 12px 0;
    color: var(--green-text);
    font-size: 12px;
  }
  .online.behind {
    color: var(--amber-text);
  }
  .notes li button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  .face,
  .net {
    margin: 10px 12px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  .net {
    padding: 10px 12px;
  }
  .lit {
    outline: 3px solid var(--s7-mark);
  }
  .fold {
    display: flex;
    gap: 8px;
    align-items: center;
    width: 100%;
    padding: 6px 10px;
    border: 0;
    background: var(--bg-card-2);
    color: inherit;
    font: inherit;
    font-size: 14px;
    text-align: left;
    cursor: pointer;
  }
  .fold small {
    color: var(--text-muted);
  }
  .fold span {
    display: inline-flex;
  }
  .shut {
    transform: rotate(-90deg);
  }
  .add {
    display: flex;
    margin: 10px 12px;
    border: 1px dashed var(--border-strong);
  }
  .add button {
    padding: 9px 14px;
    border: 0;
    border-left: 1px solid var(--border-subtle);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: 14px;
    cursor: pointer;
  }
  .add .new {
    display: flex;
    flex: 1;
    gap: 8px;
    align-items: center;
    justify-content: center;
    border-left: 0;
    color: var(--accent-text);
    font-weight: 600;
  }
  .add .usual {
    color: var(--accent-text);
  }
  .add button:hover,
  .goal {
    background: var(--accent-soft);
  }
  .ghost {
    position: fixed;
    z-index: 60;
    padding: 2px 9px;
    border: 1px solid var(--accent);
    background: var(--bg-card);
    color: var(--text-strong);
    font-size: 13px;
    pointer-events: none;
  }
  .ghost.no {
    border-color: var(--border-strong);
    color: var(--text-muted);
  }
</style>
