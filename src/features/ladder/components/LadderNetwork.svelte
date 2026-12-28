<script lang="ts">
  /**
   * One network, laid out like in TIA Portal: every element sits on one wire
   * axis, the height of a branch comes from its content, and coils stand at the
   * right rail. Nothing has a position of its own that could get out of line.
   *
   * With `editable` it takes selection and drag & drop through `ladder`.
   * Without it (simulation, preview of a proposal) it is a drawing.
   */
  import { plc } from "../../../shared/stores/plc.svelte";
  import { isModClick } from "../../../shared/lib/keys";
  import type {
    Address,
    ForceRecord,
    LadderElement,
    RungNode,
    Rung as RungType,
  } from "../../../shared/lib/types";
  import LadderElementHost from "./LadderElementHost.svelte";
  import { elementIsForced } from "../lib/simulation";
  import { seriesPowerIn, seriesPowerOut, splitRungElements } from "../lib/ladderLayout";
  import { ladder } from "../lib/ladderEditing.svelte";
  import { rungElements, slotKey, type CellSlots, type DropSlot } from "../lib/ladderPlace";

  interface Props {
    rung: RungType;
    networkNo: number;
    /** The network that takes the next instruction. */
    selected: boolean;
    selectedBranch?: number | null;
    selectedParallel?: { groupId: string; branch: number } | null;
    active: boolean;
    isElementActive: (id: string) => boolean;
    isEnergized?: (addr: Address) => boolean;
    labelFor?: (id: string, el?: LadderElement) => string;
    online?: boolean;
    /** Why the engine refused the program, when the refusal names this network. */
    error?: string;
    /** Faults found while editing, by element, group or network id. */
    issues?: ReadonlyMap<string, string[]>;
    editable?: boolean;
    /** Simulation mode: read-only program, clicks force values. */
    simulation?: boolean;
    forces?: ForceRecord[];
    onSimulateElement?: (el: LadderElement) => void;
    onReleaseElementForce?: (el: LadderElement) => void;
    onComment?: (c: string) => void;
    /** The ⋯ button. */
    onMenu?: (button: HTMLElement) => void;
  }

  let {
    rung,
    networkNo,
    selected,
    selectedBranch = null,
    selectedParallel = null,
    active,
    isElementActive,
    isEnergized = () => false,
    labelFor = () => "",
    online = false,
    error = "",
    issues = new Map(),
    editable = false,
    simulation = false,
    forces = [],
    onSimulateElement,
    onReleaseElementForce,
    onComment,
    onMenu,
  }: Props = $props();

  type Place =
    | { kind: "series"; index: number }
    | { kind: "or"; branch: number; index: number }
    | { kind: "par"; groupId: string; branch: number; index: number }
    | { kind: "coil"; index: number };

  const live = $derived(editable || simulation);
  const chosen = $derived(editable && ladder.networks.includes(rung.id));
  const collapsed = $derived(live && ladder.collapsed.has(rung.id));
  const or = $derived(rung.or_branches ?? []);
  const split = $derived(splitRungElements(rung.elements ?? []));
  const empty = $derived(split.left.length + split.right.length + or.length === 0);
  /** TIA Portal has something here that the editor cannot draw. */
  const keptFromTia = $derived(!!plc.program.metadata?.[`tia:net:${rung.id}`]);
  const all = $derived(rungElements(rung));
  const anyActive = $derived(all.some((e) => isElementActive(e.id)));
  const troubles = $derived([
    ...(issues.get(rung.id) ?? []),
    ...rung.elements.flatMap((n) => (n.type === "parallel" ? (issues.get(n.id) ?? []) : [])),
  ]);
  /** Shown in the header of a collapsed network, whose cells cannot show them. */
  const hidden = $derived(all.reduce((n, e) => n + (issues.get(e.id)?.length ?? 0), 0));

  // ── Power flow ───────────────────────────────────────────────────────────

  const conducts = (n: RungNode): boolean =>
    n.type === "parallel"
      ? n.branches.some((b) => b.length > 0 && b.every((e) => isElementActive(e.id)))
      : isElementActive(n.id);
  const pin = (els: RungNode[], i: number) => seriesPowerIn(els, i, conducts);
  const pout = (els: RungNode[], i: number) => seriesPowerOut(els, i, conducts);
  const energ = (el: LadderElement) => "address" in el && !!el.address && isEnergized(el.address);

  const rightPower = $derived(split.right.some((e) => isElementActive(e.id)));
  /** True when at least one parallel OR branch fully conducts. */
  const orMerges = $derived(or.some((b) => b.length > 0 && pout(b, b.length - 1)));
  /** Power leaving the OR merge (or the left rail when there is no OR block). */
  const feedLeft = $derived(or.length ? online && orMerges : online);
  /** Power at end of left logic (feeds all parallel coils) */
  const feedCoils = $derived(
    split.left.length ? online && pout(split.left, split.left.length - 1) : feedLeft,
  );

  // ── Drag & drop ──────────────────────────────────────────────────────────

  const drag = $derived(editable ? ladder.drag : null);
  const key = (place: Place | { kind: "start" } | { kind: "beside"; targetId: string }) =>
    slotKey({ rungId: rung.id, ...place } as DropSlot);

  /** Key of a slot between elements, when the dragged thing fits there. */
  function gapKey(place: Place | { kind: "start" }): string | undefined {
    if (!drag || (place.kind === "coil") !== drag.coil) return undefined;
    if (drag.group && (place.kind === "or" || place.kind === "par")) return undefined;
    return key(place);
  }

  function slotsFor(el: LadderElement, place: Place): CellSlots | "none" | undefined {
    if (!drag) return undefined;
    if (drag.ids.includes(el.id)) return "none";
    const next = { ...place, index: place.index + 1 };
    if (place.kind === "coil") {
      return drag.coil ? { before: key(place), after: key(next), stacked: true } : undefined;
    }
    if (drag.coil) return undefined;
    if (drag.group && place.kind !== "series") return "none";
    return {
      before: key(place),
      after: key(next),
      beside: drag.group ? undefined : key({ kind: "beside", targetId: el.id }),
    };
  }

  const endOfSeries = $derived<Place>({ kind: "series", index: split.left.length });
  const endOfCoils = $derived<Place>({ kind: "coil", index: split.right.length });
  /** Anywhere else in the network means its end. */
  const fallback = $derived(drag ? key(drag.coil ? endOfCoils : endOfSeries) : undefined);

  function selectNetwork(e: MouseEvent) {
    e.stopPropagation();
    ladder.selectNetwork(rung.id, e.shiftKey || isModClick(e) ? "toggle" : "single");
  }

  function targetBranch(e: MouseEvent, groupId: string | null, branch: number) {
    if (!editable) return;
    e.stopPropagation();
    ladder.target(rung.id, groupId === null ? branch : { groupId, branch });
  }
</script>

{#snippet gap(place: Place | { kind: "start" } | null, hot: boolean, cls = "")}
  {@const slot = place ? gapKey(place) : undefined}
  <i class="gap {cls}" class:hot data-slot={slot} aria-hidden="true">
    {#if slot}<b class="mark" class:over={ladder.over === slot}></b>{/if}
  </i>
{/snippet}

{#snippet cell(el: LadderElement, place: Place, powerIn: boolean)}
  <LadderElementHost
    element={el}
    label={labelFor(el.id, el)}
    active={isElementActive(el.id)}
    {powerIn}
    energized={energ(el)}
    {editable}
    {simulation}
    forced={elementIsForced(el, forces)}
    issues={issues.get(el.id)}
    slots={slotsFor(el, place)}
    onSimulate={() => onSimulateElement?.(el)}
    onReleaseForce={() => onReleaseElementForce?.(el)}
  />
{/snippet}

<!-- Branches between two buses; the first one runs on the main wire. -->
{#snippet group(branches: LadderElement[][], groupId: string | null, feed: boolean, out: boolean)}
  {@const ids = branches.flat().map((e) => e.id)}
  <div class="par" class:bad={groupId !== null && issues.has(groupId)} role="group" aria-label="Gałęzie równoległe">
    {#each branches as branch, bi (bi)}
      {@const at = (index: number): Place =>
        groupId === null ? { kind: "or", branch: bi, index } : { kind: "par", groupId, branch: bi, index }}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (with the keyboard, an instruction goes after the selected element) -->
      <div
        class="par-row"
        class:first={bi === 0}
        class:last={bi === branches.length - 1}
        class:target={editable &&
          (groupId === null
            ? selectedBranch === bi
            : selectedParallel?.groupId === groupId && selectedParallel.branch === bi)}
        class:feed
        class:out
        role="group"
        aria-label={`Gałąź ${bi + 1}`}
        onclick={(e) => targetBranch(e, groupId, bi)}
      >
        {#each branch as el, i (el.id)}
          {@render gap(at(i), i === 0 ? feed : online && isElementActive(branch[i - 1]!.id))}
          {@render cell(el, at(i), feed && (i === 0 || isElementActive(branch[i - 1]!.id)))}
        {/each}
        {@render gap(at(branch.length), branch.length > 0 && isElementActive(branch.at(-1)!.id), "grow")}
      </div>
    {/each}
    {#if editable && branches.length > 1}
      {#each ["left", "right"] as side (side)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Space on every element of the group does the same) -->
        <i
          class="bus-grip {side}"
          title="Kliknij, aby zaznaczyć całą grupę; przeciągnij, aby ją przenieść"
          onpointerdown={(e) => ladder.dragElement(e, ids[0]!, ids)}
          onclick={(e) => {
            e.stopPropagation();
            ladder.selectMany(ids);
          }}
        ></i>
      {/each}
    {/if}
  </div>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (the Network N button does the same from the keyboard) -->
<div
  class="net"
  class:selected
  class:chosen
  class:online={active || anyActive}
  class:invalid={!!error || troubles.length > 0}
  class:drop={!!fallback && ladder.over === fallback}
  data-rung-id={rung.id}
  data-slot={fallback}
  onclick={() => {
    if (live) ladder.target(rung.id);
  }}
  role="group"
  aria-label={`Network ${networkNo}${selected ? " (wybrana)" : ""}`}
>
  <header class="hdr">
    {#if live}
      <button
        type="button"
        class="ico"
        aria-expanded={!collapsed}
        aria-label={collapsed ? `Rozwiń Network ${networkNo}` : `Zwiń Network ${networkNo}`}
        title={collapsed ? "Rozwiń sieć" : "Zwiń sieć"}
        onclick={(e) => {
          e.stopPropagation();
          ladder.toggleCollapsed(rung.id);
        }}>{collapsed ? "▸" : "▾"}</button
      >
      <button
        type="button"
        class="badge"
        aria-pressed={chosen}
        onclick={selectNetwork}
        title="Zaznacz całą sieć (Shift dodaje kolejną)">Network {networkNo}</button
      >
    {:else}
      <span class="badge">Network {networkNo}</span>
    {/if}
    <input
      class="title"
      value={rung.comment}
      readonly={!editable}
      aria-label={`Komentarz do Network ${networkNo}`}
      oninput={(e) => {
        if (editable) onComment?.(e.currentTarget.value);
      }}
      onclick={(e) => e.stopPropagation()}
      placeholder={editable ? "Komentarz do sieci…" : ""}
    />
    {#if collapsed && hidden}
      <span class="count" title="Błędy w zwiniętej sieci">{hidden}</span>
    {/if}
    {#if collapsed}
      <span class="note">{all.length} el.</span>
    {/if}
    {#if editable && onMenu}
      <button
        type="button"
        class="ico"
        aria-haspopup="menu"
        aria-label={`Polecenia dla Network ${networkNo}`}
        title="Polecenia dla sieci"
        onclick={(e) => {
          e.stopPropagation();
          onMenu(e.currentTarget);
        }}>⋯</button
      >
    {/if}
  </header>

  {#if error}
    <p class="net-error" role="alert">{error}</p>
  {/if}
  {#each troubles as text (text)}
    <p class="net-error">{text}</p>
  {/each}

  {#if !collapsed}
    <div class="body">
      <div class="rail" class:hot={online || anyActive}></div>
      <div class="flow">
        {#if empty && keptFromTia}
          <div class="placeholder">
            Sieć z TIA Portal, której edytor nie zna. Nie działa w symulacji, a przy transferze wróci bez zmian.
          </div>
        {:else if empty}
          <div class="placeholder">
            {editable ? "Pusta sieć. Przeciągnij tu instrukcję z paska albo naciśnij 1–8." : "Pusta sieć"}
          </div>
        {:else}
          {#if or.length}
            {@render gap({ kind: "start" }, online)}
            {@render group(or, null, online, online && orMerges)}
          {/if}
          {#each split.left as node, i (node.id)}
            {@const feed = i === 0 ? feedLeft : online && pin(split.left, i)}
            {@render gap({ kind: "series", index: i }, feed)}
            {#if node.type === "parallel"}
              {@render group(node.branches, node.id, feed, online && conducts(node))}
            {:else}
              {@render cell(node, { kind: "series", index: i }, feed)}
            {/if}
          {/each}
          {@render gap(endOfSeries, feedCoils, "grow")}
          {#if split.right.length === 0}
            {@render gap(endOfCoils, feedCoils)}
          {:else}
            <div class="coils">
              {#each split.right as el, i (el.id)}
                <div class="coil-row" class:feed={feedCoils}>
                  {@render gap(null, feedCoils)}
                  {@render cell(el, { kind: "coil", index: i }, feedCoils)}
                  {@render gap(null, isElementActive(el.id) || energ(el))}
                </div>
              {/each}
            </div>
          {/if}
        {/if}
      </div>
      <div class="rail" class:hot={rightPower}></div>
    </div>
  {/if}
</div>

<style>
  .net {
    box-sizing: border-box;
    min-width: max-content;
    margin: 0 10px 10px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: var(--shadow-sm);
    transition:
      border-color 0.12s ease,
      box-shadow 0.12s ease;
  }
  .net:hover {
    border-color: var(--border-strong);
  }
  .net.online {
    border-color: color-mix(in srgb, var(--green) 50%, var(--border));
  }
  /* The network that takes the next instruction. */
  .net.selected {
    border-color: color-mix(in srgb, var(--accent) 60%, var(--border));
    box-shadow: 0 0 0 2px var(--accent-soft);
  }
  .net.invalid {
    border-color: var(--red-text);
  }
  .net.chosen {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent);
  }
  .net.drop {
    border-color: var(--green);
  }
  .net-error {
    margin: 0;
    padding: 4px 10px;
    border-bottom: 1px solid var(--red);
    background: var(--red-soft);
    color: var(--red-text);
    font-size: 12px;
    font-weight: 600;
  }

  .hdr {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 6px;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--border-subtle);
    border-radius: 7px 7px 0 0;
  }
  .hdr:last-child {
    border-bottom: 0;
    border-radius: 7px;
  }
  .net.selected .hdr {
    background: var(--accent-soft);
  }
  .net.chosen .hdr {
    background: color-mix(in srgb, var(--accent) 26%, var(--bg-card));
  }
  .badge {
    flex-shrink: 0;
    border: 0;
    padding: 3px 6px;
    border-radius: 5px;
    background: transparent;
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-strong);
  }
  .ico {
    flex-shrink: 0;
    width: 24px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1;
  }
  button.badge,
  .ico {
    cursor: pointer;
  }
  button.badge:hover,
  .ico:hover {
    background: var(--bg-hover);
    color: var(--text-strong);
  }
  .title {
    flex: 1;
    min-width: 120px;
    border: 1px solid transparent;
    background: transparent;
    font-size: 11.5px;
    padding: 2px 6px;
    color: var(--text-muted);
  }
  .title:not([readonly]):hover {
    border-color: var(--border-subtle);
  }
  .title:not([readonly]):focus {
    outline: none;
    border-color: var(--accent);
    background: var(--bg-card);
    color: var(--text);
  }
  .note {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .count {
    min-width: 16px;
    padding: 0 4px;
    box-sizing: border-box;
    border-radius: 8px;
    background: var(--red);
    color: #fff;
    font-size: 10.5px;
    font-weight: 800;
    line-height: 16px;
    text-align: center;
  }

  .body {
    display: flex;
    align-items: stretch;
    padding: 4px 10px;
  }
  .rail {
    width: 5px;
    flex-shrink: 0;
    background: var(--wire);
    border-radius: 1px;
  }
  .rail.hot {
    background: var(--wire-hot);
    box-shadow: 0 0 8px color-mix(in srgb, var(--wire-hot) 50%, transparent);
  }
  .flow {
    flex: 1;
    display: flex;
    align-items: flex-start;
    min-height: 80px;
  }
  .placeholder {
    align-self: center;
    width: 100%;
    padding: 0 16px;
    text-align: center;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  /*
   * A piece of wire between elements. Its box is as tall as a contact, so it
   * takes a drop; the wire is drawn on the axis, 46px from the top.
   * It has a width and no flex-basis: WebKit leaves the basis of an empty item
   * out of the width of the branch around it.
   */
  .gap {
    position: relative;
    display: block;
    flex: 0 0 auto;
    width: 16px;
    height: 80px;
  }
  .gap.grow {
    flex-grow: 1;
  }
  .flow > .gap.grow {
    width: 40px;
  }
  .gap::before {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    top: 45px;
    height: 2px;
    background: var(--wire);
  }
  .gap.hot::before {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 45%, transparent);
  }
  .mark {
    position: absolute;
    top: 41px;
    left: 3px;
    width: 10px;
    height: 10px;
    box-sizing: border-box;
    border: 2px solid var(--green);
    border-radius: 2px;
    background: var(--bg-card);
    z-index: 21;
    pointer-events: none;
  }
  .mark.over {
    top: 20px;
    left: 5px;
    width: 6px;
    height: 52px;
    background: var(--green);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--green) 25%, transparent);
  }

  .par {
    position: relative;
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
  }
  .par.bad {
    background: var(--red-soft);
  }
  .par-row {
    position: relative;
    display: flex;
    align-items: flex-start;
    border-radius: 4px;
  }
  .par-row.target {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  /* The buses run from the wire of the first branch to the wire of the last. */
  .par-row::before,
  .par-row::after,
  .coil-row::before {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--wire);
    z-index: 1;
  }
  .par-row::before,
  .coil-row::before {
    left: 0;
  }
  .par-row::after {
    right: 0;
  }
  .par-row.first::before,
  .par-row.first::after,
  .coil-row:first-child::before {
    top: 45px;
  }
  .par-row.last::before,
  .par-row.last::after,
  .coil-row:last-child::before {
    bottom: auto;
    height: 47px;
  }
  .par-row.first.last::before,
  .par-row.first.last::after,
  .coil-row:only-child::before {
    display: none;
  }
  .par-row.feed::before,
  .par-row.out::after,
  .coil-row.feed::before {
    background: var(--wire-hot);
    box-shadow: 0 0 4px color-mix(in srgb, var(--wire-hot) 45%, transparent);
  }
  .bus-grip {
    position: absolute;
    top: 38px;
    bottom: 26px;
    width: 10px;
    z-index: 4;
    border-radius: 4px;
    cursor: grab;
  }
  .bus-grip.left {
    left: -4px;
  }
  .bus-grip.right {
    right: -4px;
  }
  .bus-grip:hover {
    background: color-mix(in srgb, var(--accent) 35%, transparent);
  }

  .coils {
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
  }
  .coil-row {
    position: relative;
    display: flex;
    align-items: flex-start;
  }
</style>
