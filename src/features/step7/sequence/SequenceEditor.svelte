<script lang="ts">
  /** The sequence of a GRAPH block: the chart on the left, what stands in the chosen step beside it. */
  import { t } from "../../../shared/i18n/index.svelte";
  import type { MenuItem } from "../../../shared/components/menu";
  import { DELETE_KEY, isMod, withMod } from "../../../shared/lib/keys";
  import { roving } from "../../../shared/lib/roving";
  import { say } from "../../../shared/stores/announce.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import type { MirrorNet } from "../../../shared/types/mirror";
  import type { Desk } from "../desk/desk.svelte";
  import type { Load } from "../desk/drag.svelte";
  import NetworkEditor from "../ladfbd/NetworkEditor.svelte";
  import { emptyNet } from "../model/edit";
  import type { Session } from "../session/session.svelte";
  import { backOf, isStep, waysOf } from "./chain";
  import { layoutChart } from "./chart";
  import { lintSequence } from "./lint";
  import { finish, insertOne, insertPair, lead, move, openBranch, paste, pick, remove, renumber, shift, type Clip, type Done } from "./ops";
  import SequenceChart, { type Goal } from "./SequenceChart.svelte";
  import StepSheet from "./StepSheet.svelte";

  let { session, desk }: { session: Session; desk: Desk } = $props();
  const q = $derived(session.body.sequence!);
  let picked = $state.raw<ReadonlySet<string>>(new Set());
  const ways = $derived(waysOf(q));
  const chosen = $derived(new Set([...picked].filter((k) => ways.has(k))));
  const first = $derived(`S${(q.steps.find((s) => s.init) ?? q.steps[0])?.number}`);
  /** The step or transition that is written: the last one that was chosen. */
  const now = $derived([...chosen].at(-1) ?? first);
  const faults = $derived(lintSequence(q));
  const wrong = $derived(new Set(faults.filter((f) => !f.mild).map((f) => f.key)));
  let pane = $state<HTMLDivElement>();
  let sheet = $state<HTMLDivElement>();

  /** A step with its actions, or a transition; then where it leads. */
  function spoken(key: string): string {
    const number = Number(key.slice(1));
    const step = isStep(key) ? q.steps.find((s) => s.number === number) : undefined;
    const name = step?.name ?? q.transitions.find((x) => x.number === number)?.name ?? "";
    const on = ways.get(key) ?? [];
    return [
      `${step ? t("Krok") : t("Przejście")} ${key} ${name}`,
      step?.init && t("początkowy"),
      step && t("akcji: {0}", step.actions?.length ?? 0),
      wrong.has(key) && t("z błędem"),
      on.length ? t("dalej: {0}", on.join(", ")) : t("koniec"),
    ].filter(Boolean).join(", ");
  }
  function choose(key: string, more = false) {
    const next = new Set(more ? chosen : []);
    if (!next.delete(key)) next.add(key);
    picked = next;
    if (next.size) say(next.size > 1 ? t("Zaznaczono elementów: {0}", next.size) : spoken(key));
    requestAnimationFrame(() => pane?.querySelector(`[data-key="${key}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" }));
  }
  function run(done: Done) {
    if ("why" in done) return void (plc.problem = done.why);
    session.set(done.body);
    if (done.chosen.length) {
      choose(done.chosen[0]!);
      picked = new Set(done.chosen);
    }
  }
  const rename = (key: string) => {
    choose(key);
    requestAnimationFrame(() => {
      const field = sheet?.querySelector<HTMLInputElement>(".name");
      field?.focus({ preventScroll: true });
      field?.select();
    });
  };

  // -- the clipboard: whole pieces of a sequence, also for another block ---------------
  const copied = $derived(clip.now);
  const copy = () => {
    const piece = pick(session.body, chosen);
    if (piece) clip.now = $state.snapshot(piece) as Clip;
    return !!piece;
  };
  const cut = () => copy() && run(remove(session.body, chosen));
  const putIn = () => copied && run(paste(session.body, structuredClone($state.snapshot(copied) as Clip), now));
  const twice = () => {
    const piece = pick(session.body, chosen);
    if (piece) run(paste(session.body, $state.snapshot(piece) as Clip, [...chosen].at(-1)!));
  };

  const jumpTo = (): MenuItem[] => q.steps.slice(0, 200).map((s) => ({ label: `S${s.number} ${s.name}`, run: () => run(lead(session.body, now, `S${s.number}`)) }));
  function jump(x: number, y: number) {
    desk.menu = { x, y, label: t("Skok do kroku"), sections: [{ title: t("Skok do kroku"), items: jumpTo() }] };
  }
  const open = $derived(!ways.get(now)?.length);
  const TOOLS = $derived([
    { sign: "pair", label: t("Krok i przejście"), keys: "F8", go: () => run(insertPair(session.body, now)), off: false },
    { sign: "step", label: t("Krok"), keys: "", go: () => run(insertOne(session.body, now)), off: isStep(now) || !open },
    { sign: "way", label: t("Przejście"), keys: "", go: () => run(insertOne(session.body, now)), off: !isStep(now) || !open },
    { sign: "alt", label: t("Gałąź alternatywna"), keys: isStep(now) ? "Shift+F8" : "", go: () => run(openBranch(session.body, now)), off: !isStep(now) },
    { sign: "sim", label: t("Gałąź równoległa"), keys: isStep(now) ? "" : "Shift+F8", go: () => run(openBranch(session.body, now)), off: isStep(now) },
    { sign: "jump", label: t("Skok do kroku"), keys: "Shift+F12", go: (e?: MouseEvent) => jump(e?.clientX ?? 200, e?.clientY ?? 200), off: ways.get(now)!.length > (isStep(now) ? 0 : 1) },
    { sign: "end", label: t("Koniec sekwencji"), keys: "Shift+F7", go: () => run(finish(session.body, now)), off: isStep(now) && !open },
  ]);
  const SIGNS: Record<string, string> = {
    pair: "M6 2h12v7h-12zM12 9v9M7 14h10",
    step: "M5 6h14v9h-14zM12 1v5M12 15v5",
    way: "M12 2v16M6 10h12",
    alt: "M4 7h16M4 7v11M20 7v11M1 13h6M17 13h6M12 2v5",
    sim: "M3 6h18M3 9h18M6 9v9M18 9v9M12 1v5",
    jump: "M12 2v14M7 11l5 6l5 -6",
    end: "M12 2v8M12 10a4 4 0 1 0 .01 0",
  };
  function menu(e: MouseEvent, key: string) {
    e.preventDefault();
    if (!chosen.has(key)) choose(key);
    // The menu key gives no place of its own.
    const box = e.target === pane ? pane!.querySelector(`[data-key="${key}"]`)?.getBoundingClientRect() : undefined;
    desk.menu = {
      x: box?.left ?? e.clientX,
      y: box?.bottom ?? e.clientY,
      label: key,
      sections: [
        { items: TOOLS.filter((x) => !x.off).map((x) => ({ label: x.label, keys: x.keys, run: () => x.go(e) })) },
        {
          items: [
            { label: t("Zmień nazwę"), keys: "F2", icon: "edit", run: () => rename(key) },
            { label: t("Przesuń w lewo"), keys: "Alt+←", run: () => run(shift(session.body, key, -1)) },
            { label: t("Przesuń w prawo"), keys: "Alt+→", run: () => run(shift(session.body, key, 1)) },
          ],
        },
        {
          items: [
            { label: t("Wytnij"), keys: withMod("X"), run: cut },
            { label: t("Kopiuj"), icon: "copy", keys: withMod("C"), run: copy },
            { label: t("Wklej za"), keys: withMod("V"), disabled: !copied, run: putIn },
            { label: t("Powiel"), keys: withMod("D"), run: twice },
            { label: t("Usuń"), icon: "trash", keys: DELETE_KEY, danger: true, run: () => run(remove(session.body, chosen)) },
          ],
        },
        { items: [{ label: t("Ponumeruj od nowa"), title: t("S1, S2… od góry schematu"), run: () => run(renumber(session.body)) }] },
      ],
    };
  }

  function walk(key: string): string | undefined {
    if (key === "ArrowDown") return ways.get(now)?.[0];
    if (key === "ArrowUp") return backOf(ways).get(now)?.[0];
    const { nodes } = layoutChart(q);
    if (key === "Home") return first;
    if (key === "End") return nodes.at(-1)?.key;
    const here = nodes.find((n) => n.key === now)!;
    const by = key === "ArrowLeft" ? -1 : 1;
    return nodes.filter((n) => (n.col - here.col) * by > 0 && isStep(n.key) === isStep(now)).sort((a, b) => Math.abs(a.row - here.row) * 9 + Math.abs(a.col - here.col) - Math.abs(b.row - here.row) * 9 - Math.abs(b.col - here.col))[0]?.key;
  }
  function onkeydown(e: KeyboardEvent) {
    const mod = isMod(e);
    const k = e.key.toLowerCase();
    if (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) run(shift(session.body, now, e.key === "ArrowLeft" ? -1 : 1));
    else if (/^(Arrow|Home|End)/.test(e.key) && !e.altKey) {
      const to = walk(e.key);
      if (to) choose(to, e.shiftKey);
    } else if ((e.key === "F8" && !e.shiftKey) || (e.key === "F5" && e.shiftKey)) run(insertPair(session.body, now));
    else if (e.key === "F8") run(openBranch(session.body, now));
    else if (e.key === "F7" && e.shiftKey) run(finish(session.body, now));
    else if (e.key === "F12" && e.shiftKey) {
      const box = pane!.querySelector(`[data-key="${now}"]`)?.getBoundingClientRect();
      jump(box?.left ?? 200, box?.bottom ?? 200);
    } else if (e.key === "F2") rename(now);
    else if (e.key === "Enter") sheet?.querySelector<HTMLElement>(isStep(now) ? "td.wide input, .new" : "[data-net]")?.focus();
    else if (e.key === "Delete" || e.key === "Backspace") run(remove(session.body, chosen));
    else if (e.key === "Escape") picked = new Set();
    else if (mod && k === "a") picked = new Set(ways.keys());
    else if (mod && k === "c") copy();
    else if (mod && k === "x") cut();
    else if (mod && k === "v") putIn();
    else if (mod && k === "d") twice();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  // -- dragging --------------------------------------------------------------------
  const moved = (load: Load, goal: Goal): Done | null =>
    load.kind === "way" ? lead(session.body, load.from, goal.at) : load.kind === "step" ? move(session.body, load.key, goal.at, goal.to) : null;
  const takes = (load: Load, goal: Goal) => {
    const done = moved(load, goal);
    return !!done && !("why" in done);
  };
  function drop(load: Load, goal: Goal, copying: boolean) {
    if (copying && load.kind === "step") {
      const step = isStep(load.key) ? load.key : backOf(ways).get(load.key)![0]!;
      const piece = pick(session.body, new Set([step, ways.get(step)![0]!]));
      if (piece) run(paste(session.body, $state.snapshot(piece) as Clip, goal.at));
      return;
    }
    const done = moved(load, goal);
    if (done) run(done);
  }

  // -- what runs in every cycle, around the sequence -------------------------------------
  const filled = (side: "before" | "after") => (q[side] ?? []).filter((n) => n.graph?.parts.length).length;
  let told = $state<Record<string, boolean>>({});
  const nets = (side: "before" | "after", all: MirrorNet[], tag?: string) => session.set({ ...session.body, sequence: { ...session.body.sequence!, [side]: all } }, tag);
</script>

<script lang="ts" module>
  /** One for all blocks, so that a piece can go from one sequence to another. */
  const clip = $state<{ now: Clip | null }>({ now: null });
</script>

{#snippet around(side: "before" | "after", title: string, name: string)}
  <details class="around" open={told[side] ?? filled(side) > 0} ontoggle={(e) => (told = { ...told, [side]: e.currentTarget.open })}>
    <summary title={name}>{title} <small>{filled(side) || t("brak")}</small></summary>
    {#each q[side] ?? [] as net, i (i)}
      {#if net.graph}
        <div class="permanent">
          <NetworkEditor sheet="p{side}{i}" graph={net.graph} ladder={net.language.startsWith("LAD")} {desk} zoom={session.zoom} change={(graph, tag) => nets(side, session.body.sequence![side]!.map((n, k) => (k === i ? { ...n, graph } : n)), tag && `${tag}p${side}${i}`)} />
          <button type="button" onclick={() => nets(side, q[side]!.filter((_, k) => k !== i))}>{t("Usuń network")}</button>
        </div>
      {/if}
    {/each}
    <button type="button" onclick={() => nets(side, [...(q[side] ?? []), emptyNet("LAD")])}>{t("Dodaj nowy network")}</button>
  </details>
{/snippet}

{@render around("before", t("Instrukcje stałe przed sekwencją"), "Permanent pre-instructions")}
<section>
  <div class="tools" role="toolbar" aria-label={t("Elementy sekwencji")} use:roving>
    {#each TOOLS as x (x.sign)}
      <button type="button" data-tool={x.sign} disabled={x.off} title={x.keys ? `${x.label} (${x.keys})` : x.label} aria-label={x.label} onclick={(e) => { x.go(e); pane?.focus({ preventScroll: true }); }}>
        <svg width="24" height="20" viewBox="0 0 24 20"><path d={SIGNS[x.sign]} /></svg>
      </button>
    {/each}
    <span class="tell">{t("Przeciągnij krok, aby go przenieść. Kółko pod zaznaczonym elementem prowadzi linię do innego kroku.")}</span>
  </div>
  <div class="both">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="pane" bind:this={pane} tabindex="0" role="application" aria-label={t("Schemat sekwencji. Strzałki wybierają krok albo przejście, Enter otwiera jego treść, Alt i strzałki zmieniają kolejność gałęzi.")} {onkeydown} oncontextmenu={(e) => e.target === pane && menu(e, now)}>
      <SequenceChart sequence={q} {chosen} {wrong} zoom={session.zoom} {choose} edit={rename} {menu} {takes} {drop} />
    </div>
    <div class="sheet" bind:this={sheet}>
      {#key now}<StepSheet {session} {desk} key={now} {run} {choose} />{/key}
    </div>
  </div>
  {#if faults.length}
    <ul class="faults">
      {#each faults.slice(0, 12) as f, i (i)}<li class:mild={f.mild}><button type="button" onclick={() => f.key && choose(f.key)}>{f.text}</button></li>{/each}
      {#if faults.length > 12}<li>{t("i jeszcze {0}", faults.length - 12)}</li>{/if}
    </ul>
  {/if}
</section>
{@render around("after", t("Instrukcje stałe za sekwencją"), "Permanent post-instructions")}

<style>
  section,
  .around {
    margin: 10px 12px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    font-size: 14px;
  }
  summary {
    padding: 5px 10px;
    background: var(--bg-card-2);
    cursor: pointer;
  }
  small {
    color: var(--text-muted);
  }
  .permanent {
    padding: 8px 12px;
  }
  .around button {
    margin: 6px 12px;
    padding: 3px 10px;
    border: 1px dashed var(--border-strong);
    background: none;
    color: var(--accent-text);
    font: inherit;
    cursor: pointer;
  }
  .tools {
    display: flex;
    gap: 2px;
    align-items: center;
    padding: 3px 8px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card-2);
  }
  .tools button {
    display: grid;
    place-items: center;
    width: 36px;
    height: 30px;
    border: 1px solid transparent;
    background: none;
    color: var(--text-strong);
    cursor: pointer;
  }
  .tools button:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .tools button:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .tools path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
  }
  .tell {
    margin-left: 12px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .both {
    display: grid;
    grid-template-columns: minmax(260px, 1fr) minmax(340px, 1fr);
  }
  .pane {
    max-height: calc(100vh - 260px);
    min-height: 320px;
    overflow: auto;
    border-right: 1px solid var(--border);
    outline-offset: -2px;
  }
  .sheet {
    max-height: calc(100vh - 260px);
    overflow: auto;
    padding: 10px 12px;
  }
  .faults {
    margin: 0;
    padding: 6px 12px;
    border-top: 1px solid var(--border);
    color: var(--cds-text-error);
    font-size: 12px;
    list-style: none;
  }
  .faults .mild {
    color: var(--amber-text);
  }
  .faults button {
    padding: 1px 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .faults button:hover {
    text-decoration: underline;
  }
</style>
