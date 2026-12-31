<script lang="ts" module>
  /** What a comparison of two versions says about an element. */
  export interface ElementMark {
    kind: "added" | "removed" | "changed" | "moved";
    text: string;
  }
</script>

<script lang="ts">
  /**
   * One instruction on the diagram: labels, glyph from the registry, selection and
   * the zones that take a dragged element. The wire always enters 46px below the
   * top edge, so contacts, blocks and branches line up by themselves.
   */
  import { t } from "../../../shared/i18n/index.svelte";
  import { isModClick } from "../../../shared/lib/keys";
  import type { LadderElement } from "../../../shared/types";
  import { formatAddress } from "../../../shared/ladder/address/addressFormat";
  import { fieldsOf, TYPE_NAMES } from "../../../shared/ladder/elementFields";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { ladder } from "../lib/ladderEditing.svelte";
  import type { CellSlots } from "../../../shared/ladder/ladderPlace";
  import { resolveStrokes } from "../lib/strokeColors";
  import { getRegistryEntry, isCoilType, isFbType } from "../../../shared/ladder/elements";
  import { provideCell } from "../../../shared/ladder/elements/_shared/cellContext";
  import InlineValue from "./shared/InlineValue.svelte";

  interface Props {
    element: LadderElement;
    active: boolean;
    powerIn?: boolean;
    energized?: boolean;
    /** Optional symbolic name shown above the element (e.g. BTN_START). */
    label?: string;
    /** The program can be edited here. Without it the cell is only a drawing. */
    editable?: boolean;
    /** Simulation mode: clicking changes the value instead of editing the program. */
    simulation?: boolean;
    forced?: boolean;
    /** Faults found while editing. */
    issues?: string[];
    mark?: ElementMark;
    /** Where a dragged element would go; "none" refuses it here. */
    slots?: CellSlots | "none";
    onSimulate?: () => void;
    onReleaseForce?: () => void;
  }

  let {
    element,
    active,
    powerIn = false,
    energized = false,
    label = "",
    editable = false,
    simulation = false,
    forced = false,
    issues = [],
    mark,
    slots,
    onSimulate,
    onReleaseForce,
  }: Props = $props();

  const MARKS = { added: "+", removed: "−", changed: "~", moved: "↔" };
  const entry = $derived(getRegistryEntry(element.type));
  const def = $derived(entry.def);
  const Glyph = $derived(entry.Glyph);

  const isCoil = $derived(isCoilType(element.type));
  const isFb = $derived(isFbType(element.type));
  const isWire = $derived(element.type === "wire");

  const strokes = $derived(resolveStrokes({ active, powerIn, energized, isCoil }));

  const lit = $derived(active || energized);
  /** Left rail stub hot when power arrives; right follows element conduction / coil force. */
  const leftHot = $derived(powerIn || active);
  const rightHot = $derived(isCoil ? energized || active : active);

  const topLabel = $derived(def.topLabel(element, formatAddress));
  const bottomLabel = $derived(def.bottomLabel(element, formatAddress));

  const selected = $derived(editable && ladder.selected.has(element.id));
  const fresh = $derived(editable && ladder.fresh === element.id);
  const dragged = $derived(ladder.drag?.ids.includes(element.id) ?? false);
  const field = $derived(
    editable && ladder.inline?.elementId === element.id ? ladder.inline.field : null,
  );
  const running = $derived(plc.status?.run_state === "run");
  /** What the drawing shows by the thickness and the colour of its lines, for the one who cannot see it. */
  const state = $derived(
    [
      running && (isCoil ? (lit ? t("wzbudzona") : t("niewzbudzona")) : active ? t("przewodzi") : t("nie przewodzi")),
      forced && t("wymuszone"),
    ].filter(Boolean),
  );
  const name = $derived([[TYPE_NAMES()[element.type], label, topLabel].filter(Boolean).join(" "), ...state].join(", "));

  provideCell({
    input: InlineValue,
    get element() {
      return element;
    },
    get editable() {
      return editable;
    },
    get field() {
      return field;
    },
    get powerIn() {
      return leftHot;
    },
    get powerOut() {
      return rightHot;
    },
    start: (key) => ladder.startInline(element.id, key),
  });

  const typing = (e: Event) => !!(e.target as HTMLElement | null)?.closest?.(".inline-value");
  const adds = (e: MouseEvent) => e.shiftKey || isModClick(e);

  function onClick(e: MouseEvent) {
    if (typing(e)) {
      e.stopPropagation();
      return;
    }
    if (simulation) {
      e.stopPropagation();
      onSimulate?.();
    } else if (editable) {
      e.stopPropagation();
      ladder.select(element.id, adds(e) ? "toggle" : "single");
    }
  }

  function onDblClick(e: MouseEvent) {
    if (!editable || typing(e) || adds(e)) return;
    e.stopPropagation();
    ladder.openProperties(element.id);
  }

  function onKey(e: KeyboardEvent) {
    if (e.target !== e.currentTarget) return;
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    e.stopPropagation();
    if (simulation) onSimulate?.();
    else if (!editable) return;
    else if (e.key === "Enter") ladder.openProperties(element.id);
    else ladder.select(element.id, "toggle");
  }

  /** Tab moves the selection too; a click has its own rules. */
  function onFocus(e: FocusEvent) {
    const cell = e.currentTarget as HTMLElement;
    if (!editable || e.target !== cell || selected || !cell.matches(":focus-visible")) return;
    ladder.select(element.id);
  }

  function editAddress(e: MouseEvent) {
    if (adds(e)) return;
    const first = fieldsOf(element)[0];
    if (!first) return;
    e.stopPropagation();
    ladder.startInline(element.id, first.key);
  }
</script>

<div
  class="cell"
  class:lit
  class:energized
  class:fb={isFb}
  class:wire-only={isWire}
  class:coil={isCoil}
  class:edge={def.cellClass === "edge"}
  class:editable
  class:simulation
  class:forced
  class:selected={selected && !fresh}
  class:fresh
  class:dragged
  class:editing={field !== null}
  class:bad={issues.length > 0}
  class:blocks={ladder.blocking.has(element.id)}
  draggable="false"
  data-element-id={element.id}
  data-forced={forced ? "true" : undefined}
  data-slot={slots === "none" ? "" : undefined}
  onpointerdown={(e) => {
    if ((editable || simulation) && !typing(e)) ladder.dragElement(e, element.id);
  }}
  onclick={onClick}
  ondblclick={onDblClick}
  onkeydown={onKey}
  onfocus={onFocus}
  {...editable || simulation ? { role: "group", tabindex: ladder.stop === element.id ? 0 : -1, "aria-roledescription": t("element drabinki") } : { role: "img" }}
  aria-label={selected && !fresh ? t("{0}, zaznaczone", name) : name}
  title={simulation
    ? forced
      ? t("Wymuszone. Kliknij, aby zmienić wartość; F zwalnia")
      : t("Kliknij, aby zmienić wartość. Prawy przycisk: wymuś")
    : undefined}
>
  {#if simulation && forced}
    <button
      type="button"
      class="force-badge"
      title={t("Wymuszone. Kliknij, aby zwolnić")}
      aria-label={t("Zwolnij wymuszenie")}
      onclick={(e) => {
        e.stopPropagation();
        onReleaseForce?.();
      }}>F</button
    >
  {/if}
  {#if editable && !field}
    <button
      type="button"
      class="cross"
      tabindex="-1"
      title={t("Usuń ten element (klawisz Delete)")}
      aria-label={t("Usuń: {0}", name)}
      onpointerdown={(e) => e.stopPropagation()}
      ondblclick={(e) => e.stopPropagation()}
      onclick={(e) => (e.stopPropagation(), ladder.removeOne(element.id))}>×</button
    >
  {/if}
  {#if mark}
    <span class="mark {mark.kind}" role="img" title={mark.text} aria-label={mark.text}>{MARKS[mark.kind]}</span>
  {/if}
  {#if issues.length}
    <span class="issue" role="img" title={issues.join("\n")} aria-label={issues.join(" ")}>!</span>
  {/if}

  <!-- A member of a data block has only its name, which stands where the address does. -->
  {#if label && label !== topLabel && !topLabel.startsWith(`${label}.`) && (field === null || isFb)}
    <div class="label sym" title={label}>{label}</div>
  {/if}

  {#if !isFb && !isWire}
    {#if field !== null}
      <div class="label top typing"><InlineValue {element} {field} /></div>
    {:else if editable}
      <button
        type="button"
        class="label top"
        class:hot={lit}
        tabindex="-1"
        title={t("{0} — kliknij, aby zmienić", topLabel)}
        onclick={editAddress}>{topLabel}</button
      >
    {:else}
      <div class="label top" class:hot={lit}>{topLabel}</div>
    {/if}
    <i class="thru left" class:hot={leftHot} aria-hidden="true"></i>
    <i class="thru right" class:hot={rightHot} aria-hidden="true"></i>
  {/if}

  <div class="glyph">
    <Glyph
      {element}
      strokeIn={strokes.strokeIn}
      strokeOut={strokes.strokeOut}
      strokeBody={strokes.strokeBody}
      fillCoil={strokes.fillCoil}
      sw={strokes.sw}
      {active}
    />
  </div>

  {#if bottomLabel && !isFb}
    <div class="label bot" class:hot={lit}>{bottomLabel}</div>
  {/if}

  {#if slots && slots !== "none"}
    <div class="zones" class:stacked={slots.stacked} class:split={!!slots.beside}>
      <i class="zone" data-slot={slots.before} class:over={ladder.over === slots.before}></i>
      {#if slots.beside}
        <i class="zone beside" data-slot={slots.beside} class:over={ladder.over === slots.beside}></i>
      {/if}
      <i class="zone" data-slot={slots.after} class:over={ladder.over === slots.after}></i>
    </div>
  {/if}
</div>

<style>
  .cell {
    /* Glyph width; the wire stubs fill the rest of the cell on both sides. */
    --gw: 56px;
    position: relative;
    box-sizing: border-box;
    width: 88px;
    height: 80px;
    flex-shrink: 0;
    cursor: default;
  }
  .cell.fb {
    width: max-content;
    height: auto;
    min-height: 80px;
    padding: 16px 0 8px;
  }
  .cell.wire-only {
    --gw: 28px;
    width: 40px;
  }
  .cell.edge {
    --gw: 64px;
  }
  .cell.editable {
    cursor: grab;
    user-select: none;
    -webkit-user-select: none;
    touch-action: none;
  }
  .cell.simulation {
    cursor: pointer;
  }
  .cell.editable:hover,
  .cell.simulation:hover {
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }
  .cell:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }
  .cell.bad {
    box-shadow: inset 0 0 0 1.5px var(--red);
    background: var(--red-soft);
  }
  /* The cause that "Dlaczego nie działa?" names. */
  .cell.blocks {
    background: var(--amber-soft);
    box-shadow: inset 0 0 0 2px var(--amber);
  }
  .cell.selected {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  /* Just put in: the next instruction goes to the mark behind it. */
  .cell.fresh {
    box-shadow: inset -3px 0 0 var(--green);
  }
  .cross {
    position: absolute;
    top: 1px;
    right: 1px;
    z-index: 10;
    display: none;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    background: var(--red-solid);
    color: var(--cds-text-on-color);
    font-size: 15px;
    font-weight: 600;
    line-height: 18px;
    cursor: pointer;
  }
  .cell:hover > .cross,
  .cell.selected > .cross {
    display: block;
  }
  .cell.dragged {
    opacity: 0.35;
  }
  .cell.editing {
    z-index: 60;
    cursor: default;
  }

  .force-badge {
    position: absolute;
    top: 2px;
    left: 2px;
    z-index: 9;
    width: 20px;
    height: 18px;
    padding: 0;
    border: 1px solid var(--amber);
    background: var(--amber);
    color: black;
    font-size: 12px;
    font-weight: 600;
    line-height: 1;
    cursor: pointer;
  }
  .force-badge:hover {
    filter: brightness(1.1);
  }
  /* A comparison of two versions; the sign says the same as the colour. */
  .mark {
    position: absolute;
    left: 1px;
    bottom: 1px;
    z-index: 9;
    width: 16px;
    height: 16px;
    background: var(--mark);
    color: var(--bg-card);
    font-family: var(--font-mono);
    font-size: 13px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
    cursor: help;
  }
  .mark.added {
    --mark: var(--green-text);
  }
  .mark.removed {
    --mark: var(--red-text);
  }
  .mark.changed,
  .mark.moved {
    --mark: var(--amber-text);
  }
  .cell:has(> .mark.added) {
    background: color-mix(in srgb, var(--green) 24%, transparent);
    box-shadow: inset 0 0 0 2px var(--green-text);
  }
  .cell:has(> .mark.removed) {
    background: color-mix(in srgb, var(--red) 22%, transparent);
    box-shadow: inset 0 0 0 2px var(--red-text);
  }
  .cell:has(> .mark.changed) {
    background: color-mix(in srgb, var(--amber) 28%, transparent);
    box-shadow: inset 0 0 0 2px var(--amber-text);
  }
  .cell:has(> .mark.moved) {
    box-shadow: inset 0 0 0 2px var(--amber-text);
  }
  .issue {
    position: absolute;
    right: 3px;
    bottom: 3px;
    z-index: 9;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--red-solid);
    color: var(--cds-text-on-color);
    font-size: 12px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
    cursor: help;
  }

  .thru {
    position: absolute;
    top: 45px;
    height: 2px;
    /* 2px overshoot into the glyph makes the join seamless. */
    width: calc((100% - var(--gw)) / 2 + 2px);
    background: var(--wire);
    pointer-events: none;
  }
  .thru.left {
    left: 0;
  }
  .thru.right {
    right: 0;
  }
  .thru.hot {
    top: 44px;
    height: 4px;
    background: var(--wire-hot);
  }

  .glyph {
    position: absolute;
    top: 46px;
    left: 50%;
    transform: translate(-50%, -50%);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .cell.fb .glyph {
    position: static;
    transform: none;
  }

  .label {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    box-sizing: border-box;
    max-width: 100%;
    padding: 0 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    letter-spacing: 0;
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
    line-height: 14px;
    color: var(--text-strong);
    z-index: 3;
  }
  .label.sym {
    top: 2px;
    font-size: 12px;
    font-weight: 600;
  }
  .label.top {
    top: 15px;
  }
  button.label {
    border: 0;
    background: transparent;
    cursor: text;
  }
  button.label:hover {
    background: var(--accent-soft);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .label.typing {
    top: 9px;
    max-width: none;
    padding: 0;
    overflow: visible;
    white-space: normal;
  }
  .label.bot {
    top: 64px;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-muted);
  }
  .label.hot {
    color: var(--green-text);
  }
  .cell.energized .label.top {
    color: var(--green-text);
    font-weight: 600;
  }

  /* Drag & drop: left third = before, right third = after, middle = in parallel. */
  .zones {
    position: absolute;
    inset: 0;
    z-index: 20;
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .zones.split {
    grid-template-columns: 30% 40% 30%;
  }
  .zones.stacked {
    grid-template-columns: none;
    grid-template-rows: 1fr 1fr;
  }
  .stacked .zone.over:first-child {
    box-shadow: 0 -3px 0 var(--green);
  }
  .stacked .zone.over:last-child {
    box-shadow: 0 3px 0 var(--green);
  }
  /* The branch that would appear below the element. */
  .zone.beside {
    position: relative;
  }
  .zone.beside::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 2px;
    width: 9px;
    height: 9px;
    margin-left: -5px;
    border: 2px solid var(--green);
    box-sizing: border-box;
    background: var(--bg-card);
  }
  .zone.beside.over::before {
    content: "";
    position: absolute;
    inset: 46px -70% 5px;
    border: 3px solid var(--green);
    border-top: 0;
  }
  .zone.beside.over::after {
    background: var(--green);
  }
</style>
