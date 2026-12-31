<script lang="ts">
  /** A LAD or FBD network that is written: one chooses, types, drags, and the drawing arranges itself. */
  import type { MenuItem, MenuSection } from "../../../shared/components/menu";
  import { t } from "../../../shared/i18n/index.svelte";
  import { DELETE_KEY, isMod, isModClick, withMod } from "../../../shared/lib/keys";
  import { say } from "../../../shared/stores/announce.svelte";
  import { keymap } from "../../../shared/stores/keymap.svelte";
  import type { MirrorGraph } from "../../../shared/types/mirror";
  import { mirror } from "../../mirror/mirror.svelte";
  import type { Desk } from "../desk/desk.svelte";
  import { drag, type Load } from "../desk/drag.svelte";
  import { INSTRUCTIONS, isCoil, known, pinsOf, pinType } from "../model/instructions";
  import { addToWatch } from "../../sim7/valueMenu.svelte";
  import { callPart, operandOf, resize, setOperand } from "../model/edit";
  import { typeAt, writings } from "../model/literal";
  import GraphSvg from "./GraphSvg.svelte";
  import { layoutGraph } from "./graphLayout";
  import { lintGraph } from "./lint";
  import { fixed, nameOf, spotKey, type Spot } from "./ladEdit";
  import { about, joinTargets } from "./told";
  import { aims, fieldsOf, isLadder, nearest, pinSpots, type Aim } from "./spots";

  let { sheet: key, graph, ladder, desk, zoom = 1, change }: {
    /** The name of the network on the page. */
    sheet: string;
    graph: MirrorGraph;
    ladder: boolean;
    desk: Desk;
    zoom?: number;
    change: (graph: MirrorGraph, kind?: string) => void;
  } = $props();

  let root = $state<HTMLDivElement>();
  const scale = $derived(1.2 * zoom);
  const plan = $derived(layoutGraph(graph, ladder, (text) => mirror.shown(text)));
  const lad = $derived(isLadder(plan) ? plan : null);
  const fields = $derived(fieldsOf(plan));
  const pins = $derived(pinSpots(graph, plan));
  const mine = $derived(desk.active === key);
  const faults = $derived(lintGraph(graph, ladder));
  const width = $derived(plan.width + 40);
  const height = $derived(Math.max(plan.height, 40) + 14);

  $effect(() => {
    const sheet = {
      key,
      graph: () => graph,
      ladder: () => ladder,
      change: (next: MirrorGraph, kind?: string) => change(next, kind),
      where,
      focus: () => root?.focus({ preventScroll: true }),
    };
    return desk.add(sheet);
  });

  const svg = () => root!.querySelector("svg")!.getBoundingClientRect();
  function where(part: number, pin: string) {
    const box = plan.boxes.find((b) => b.id === part);
    const field = fields.find((f) => f.part === part && f.pin === pin);
    if (!root) return null;
    const at = svg();
    const p = field ?? (box ? { x: box.x + (pinsOf(box.part!).outs.includes(pin) ? box.width + 16 : -100), y: box.y } : { x: 40, y: 10 });
    return { x: at.left + p.x * scale, y: at.top + (p.y + 4) * scale };
  }
  /** From the window to the drawing. */
  function inside(x: number, y: number): [number, number] {
    const at = svg();
    return [(x - at.left) / scale, (y - at.top) / scale - 4];
  }

  // -- dropping ---------------------------------------------------------------------
  let possible = $state.raw<Aim[]>([]);
  let aim = $state.raw<Aim | null>(null);
  let tried: Load | null = null;
  const target = {
    over(load: Load, x: number, y: number) {
      if (tried !== load) {
        tried = load;
        possible = aims(graph, ladder, plan, load, key, desk.scope());
      }
      aim = nearest(possible, ...inside(x, y));
      return !!aim;
    },
    leave() {
      dropped = aim;
      tried = null;
      possible = [];
      aim = null;
    },
    drop(load: Load, copy: boolean) {
      if (dropped) void take(load, dropped, copy);
    },
  };
  let dropped: Aim | null = null;

  async function take(load: Load, to: Aim, copy: boolean) {
    const own = desk.sheet(key);
    if (!own) return;
    if (load.kind === "instruction") return void desk.insert(load.what, to.spot, key);
    if (load.kind === "parts") return void desk.move(load.sheet, load.ids, own, to.spot, copy);
    if (load.kind === "wire") {
      if (to.to) desk.closeBranch(load.from, to.to, key);
      else if ("pin" in to.spot) desk.wire(key, load.from, load.pin, to.spot.id, to.spot.pin);
      return;
    }
    if (load.kind === "operand" && to.field) {
      const f = to.field;
      desk.entry = { sheet: key, part: f.part, pin: f.pin, text: load.text, x: 0, y: 0, whole: false };
      return desk.commit(load.text, "stay");
    }
    if (load.kind === "block") {
      await mirror.load(load.id);
      const item = mirror.item(load.id);
      if (item) void desk.put(own, callPart(graph, item), to.spot);
    }
  }

  // -- clicking ---------------------------------------------------------------------
  function press(e: PointerEvent, id: number) {
    if (e.button !== 0) return;
    e.stopPropagation();
    root?.focus({ preventScroll: true });
    const more = isModClick(e) || e.shiftKey;
    if (!desk.isChosen(key, id) || more) desk.choose(key, [id], more);
    desk.fresh = 0;
    const part = graph.parts.find((p) => p.id === id);
    if (!part || fixed(part) || more) return;
    drag.press(e, { kind: "parts", sheet: key, ids: desk.ids }, desk.ids.size > 1 ? t("{0} elementów", desk.ids.size) : nameOf(part));
  }
  function pressField(e: PointerEvent, f: (typeof fields)[number]) {
    if (e.button !== 0) return;
    e.stopPropagation();
    const again = desk.isChosen(key, f.part) && desk.ids.size === 1;
    desk.choose(key, [f.part]);
    desk.fresh = 0;
    if (!f.text || again) {
      e.preventDefault();
      return desk.write(key, f.part, f.pin);
    }
    root?.focus({ preventScroll: true });
    mirror.select(f.text, true);
    drag.press(e, { kind: "operand", text: f.text }, f.text);
  }
  function point(e: PointerEvent, spot: Spot | null) {
    if (e.button !== 0) return;
    e.stopPropagation();
    root?.focus({ preventScroll: true });
    desk.point(key, spot);
  }

  /** The numbers of an element, or the one at `pin`, each to be written decimal, hexadecimal or binary. */
  function numbers(id: number, pin?: string): MenuSection[] {
    const part = graph.parts.find((p) => p.id === id);
    const names = { dec: t("Dziesiętnie"), hex: t("Szesnastkowo"), bin: t("Binarnie") };
    return Object.entries(part?.reads ?? {}).filter(([at]) => !pin || at === pin).map(([at, text]) => ({
      title: t("Zapis stałej {0}", text),
      items: writings(text, typeAt(part!, at, desk.scope())).map((w) => ({ label: `${names[w.format]}: ${w.text}`, checked: w.now, run: () => w.now || change(setOperand(graph, id, at, w.text)) })),
    }));
  }

  function menu(e: MouseEvent, id: number, at?: string) {
    e.preventDefault();
    e.stopPropagation();
    // The menu key gives no place: the chosen element is meant.
    const [one] = desk.ids;
    const byKey = !id && e.target === root && mine && desk.ids.size === 1 && one !== undefined;
    if (byKey) id = one;
    const spot = (byKey && where(id, "")) || { x: e.clientX, y: e.clientY };
    if (id && !desk.isChosen(key, id)) desk.choose(key, [id]);
    else if (!id) desk.active = key;
    const part = graph.parts.find((p) => p.id === id);
    const items: MenuItem[] = [];
    if (part) {
      const pin = desk.cursor?.at === "input" ? desk.cursor.pin : "";
      if (part.name === "Contact" && ladder) items.push({ label: t("Neguj"), keys: "Alt+F9", run: () => desk.negate(key, id, "operand") });
      else if (pin) items.push({ label: t("Neguj"), run: () => desk.negate(key, id, pin) });
      if (known(part)?.more) {
        items.push({ label: known(part)!.more === "in" ? t("Dodaj wejście") : t("Dodaj wyjście"), icon: "plus", run: () => desk.grow(key, id) });
        items.push({ label: known(part)!.more === "in" ? t("Usuń ostatnie wejście") : t("Usuń ostatnie wyjście"), disabled: resize(graph, id, -1) === graph, run: () => change(resize(graph, id, -1)) });
      }
      if (ladder && !isCoil(part)) items.push({ label: t("Styk równolegle"), keys: "Shift+F10", run: () => void desk.parallel() });
      items.push({ label: t("Połącz z…"), keys: ladder ? withMod("Shift+L") : "Shift+F9", run: () => setTimeout(join) });
      if (part.call) items.push({ label: t("Wejdź do {0}", part.name), icon: "folder-open", run: () => mirror.goTo(part.name) });
      const text = operandOf(part, "operand");
      if (text) items.push({ label: t("Dodaj do Watch"), icon: "eye", run: () => addToWatch(text) });
      if (text) items.push({ label: t("Pokaż użycia {0}", text), icon: "search", run: () => mirror.select(text, true) });
    }
    desk.menu = {
      ...spot,
      label: t("Network"),
      sections: [
        ...numbers(id, at),
        ...(part && desk.kinOf(part, ladder).length > 1 ? [{ title: t("Zamień na"), items: kin(id) }] : []),
        { items },
        {
          items: [
            { label: t("Wytnij"), keys: withMod("X"), disabled: !desk.ids.size, run: () => desk.cutOut() },
            { label: t("Kopiuj"), icon: "copy", keys: withMod("C"), disabled: !desk.ids.size, run: () => desk.copy() },
            { label: t("Wklej"), keys: withMod("V"), disabled: !desk.canPaste, run: () => void desk.paste() },
            { label: t("Powiel"), keys: withMod("D"), disabled: !desk.ids.size, run: () => void desk.duplicate() },
            { label: t("Usuń"), icon: "trash", keys: DELETE_KEY, danger: true, disabled: !desk.ids.size, run: () => desk.remove() },
          ],
        },
      ],
    };
  }
  function kin(id: number): MenuItem[] {
    const part = graph.parts.find((p) => p.id === id);
    if (!part) return [];
    const not = part.name === "Contact" && !!part.negated?.includes("operand");
    return desk.kinOf(part, ladder).map((what) => ({ label: what.title, title: what.about, checked: what.name === part.name && !!what.negated === not, run: () => desk.become(key, id, what) }));
  }
  function choose(e: MouseEvent, items: MenuItem[], label: string) {
    e.stopPropagation();
    desk.menu = { x: e.clientX, y: e.clientY, label, sections: [{ items }] };
  }
  function types(id: number): MenuItem[] {
    const part = graph.parts.find((p) => p.id === id);
    const all = (part && known(part)?.types) || [];
    return (part?.choices ?? []).flatMap(([name, now], i, { length }) => all.map((type): MenuItem => ({
      label: length > 1 ? (i ? t("na {0}", type) : t("z {0}", type)) : type,
      checked: type === now,
      run: () => desk.choice(key, id, name, type),
    })));
  }

  // -- for a screen reader -----------------------------------------------------------
  // The focus stays on the paper and only a frame moves, so what it is on is said.
  $effect(() => {
    if (!mine || desk.entry || document.activeElement !== root) return;
    const text = about(graph, desk.ids);
    if (text) say(text);
  });
  /** Lines without a mouse: every place that the chosen output or open branch can go to. */
  function join() {
    const [id] = desk.ids;
    const goals = id === undefined ? [] : joinTargets(graph, ladder, plan, key, id, desk.scope());
    if (!goals.length) return void say(t("Stąd nie ma dokąd poprowadzić linii."));
    const at = where(id!, "") ?? { x: 200, y: 200 };
    desk.menu = {
      ...at,
      label: t("Połącz z"),
      sections: [{ title: t("Połącz z"), items: goals.map((g) => ({ label: g.label, run: () => (g.aim.to ? desk.closeBranch(id, g.aim.to, key) : "pin" in g.aim.spot && desk.wire(key, id!, g.pin, g.aim.spot.id, g.aim.spot.pin)) })) }],
    };
  }

  // -- keys ------------------------------------------------------------------------
  const pick = (name: string, negated = false) => INSTRUCTIONS().find((i) => i.name === name && !!i.negated === negated)!;
  function onkeydown(e: KeyboardEvent) {
    if (e.target !== root) return;
    const mod = isMod(e);
    const k = `${mod ? "Mod+" : ""}${e.altKey ? "Alt+" : ""}${e.shiftKey ? "Shift+" : ""}${e.key.length === 1 ? e.key.toLowerCase() : e.key}`;
    const run = (work: () => unknown) => {
      e.preventDefault();
      e.stopPropagation();
      void work();
    };
    if (keymap.pressed(e) && mod) return;
    // As in TIA Portal, also on a Mac: Command with these digits takes a picture of the screen.
    if (e.ctrlKey && e.shiftKey && (e.code === "Digit3" || e.code === "Digit4")) {
      const [id] = desk.ids;
      return run(() => (e.code === "Digit4" ? desk.invert() : id === undefined ? 0 : desk.grow(key, id)));
    }
    const keys: Record<string, () => unknown> = {
      F9: () => desk.insert(ladder ? pick("Contact") : pick("A")),
      "Shift+F2": () => desk.insert(ladder ? pick("Contact") : pick("A")),
      F10: () => desk.insert(ladder ? pick("Contact", true) : pick("O")),
      "Shift+F3": () => desk.insert(ladder ? pick("Contact", true) : pick("O")),
      F8: () => desk.emptyBox(),
      "Shift+F5": () => desk.emptyBox(),
      "Shift+F7": () => desk.insert(pick("Coil")),
      "Shift+F8": () => desk.openBranch(),
      "Shift+F9": () => (ladder ? desk.closeBranch() : join()),
      "Mod+Shift+l": join,
      "Shift+F10": () => desk.parallel(),
      "Alt+F9": () => desk.invert(),
      Delete: () => desk.remove(),
      Backspace: () => desk.remove(),
      Enter: () => desk.writeFirst(),
      F2: () => desk.writeFirst(),
      ArrowRight: () => desk.step(1),
      ArrowLeft: () => desk.step(-1),
      ArrowDown: () => level(1),
      ArrowUp: () => level(-1),
      "Shift+ArrowRight": () => desk.step(1, true),
      "Shift+ArrowLeft": () => desk.step(-1, true),
      Home: () => plan.boxes[0] && desk.choose(key, [plan.boxes[0].id]),
      End: () => plan.boxes.length && desk.choose(key, [plan.boxes.at(-1)!.id]),
      Escape: () => (desk.menu ? (desk.menu = null) : desk.point(key, null)),
      "Mod+a": () => desk.chooseAll(),
      "Mod+c": () => desk.copy(),
      "Mod+x": () => desk.cutOut(),
      "Mod+v": () => desk.paste(),
      "Mod+d": () => desk.duplicate(),
    };
    const work = keys[k];
    if (work) return run(work);
    // Typing at an element begins with its operand.
    if (!mod && !e.altKey && e.key.length === 1 && e.key !== " " && desk.ids.size === 1) run(() => desk.writeFirst(e.key));
  }
  /** The nearest element in the line above or below. */
  function level(by: 1 | -1) {
    const now = plan.boxes.find((b) => desk.ids.has(b.id));
    if (!now) return desk.step(by);
    const mid = (b: { x: number; width: number }) => b.x + b.width / 2;
    const next = plan.boxes
      .filter((b) => (b.y - now.y) * by > 12)
      .sort((a, b) => Math.abs(a.y - now.y) * 3 + Math.abs(mid(a) - mid(now)) - Math.abs(b.y - now.y) * 3 - Math.abs(mid(b) - mid(now)))[0];
    if (next) desk.choose(key, [next.id]);
  }

  // -- marks -----------------------------------------------------------------------
  let hovered = $state(0);
  const marked = $derived(plan.boxes.find((b) => b.id === (hovered || (mine && desk.ids.size === 1 ? [...desk.ids][0] : 0))));
  const cursor = $derived.by(() => {
    if (!mine || !desk.cursor) return null;
    const { cursor: c } = desk;
    if (!lad) return pins.find((p) => spotKey(p.spot) === spotKey(c)) ?? null;
    if (c.at === "branch") {
      const from = lad.wires.filter((w) => w.from === c.id && w.points[0]![1] === w.points.at(-1)![1]).at(-1);
      return from ? { x: from.points[0]![0] + 6, y: from.points[0]![1], down: true } : null;
    }
    return lad.places.find((p) => spotKey(p.spot) === spotKey(c)) ?? null;
  });
  const down = $derived(!!cursor && ("down" in cursor || desk.cursor?.at === "rung" || desk.cursor?.at === "under"));
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="paper"
  class:mine
  class:aimed={!!drag.load && possible.length > 0}
  data-net={key}
  bind:this={root}
  tabindex="0"
  role="application"
  aria-roledescription={t("edytor sieci")}
  aria-label={t("Network, elementów: {0}. Strzałki wybierają, Enter wpisuje zmienną, klawisz menu pokazuje polecenia.", graph.parts.length)}
  use:drag.take={target}
  {onkeydown}
  onfocus={() => { if (desk.active !== key) desk.point(key, null); }}
  onpointerdown={(e) => point(e, null)}
  oncontextmenu={(e) => menu(e, 0)}
>
  <GraphSvg {graph} {ladder} {scale} drawn={{ ...plan, width, height }}>
    {#if lad}
      {#each lad.wires as w, i (i)}
        {#if w.branch?.length}
          <path class="line" role="presentation" d="M{w.points.map((p) => p.join(' ')).join('L')}" onpointerdown={(e) => { point(e, null); desk.choose(key, w.branch!, e.shiftKey); }} />
        {/if}
      {/each}
      {#each lad.places.filter((p) => ["before", "after", "rung"].includes(p.spot.at)) as p (spotKey(p.spot))}
        <rect class="place" role="presentation" data-spot={spotKey(p.spot)} x={p.x - 6} y={p.y - 9} width="12" height="18" onpointerdown={(e) => point(e, p.spot)} />
      {/each}
      {#each lad.loose as l (l.id)}
        <g class="loose" role="presentation" transform="translate({l.x} {l.y})" onpointerdown={(e) => { e.stopPropagation(); drag.press(e, { kind: "wire", sheet: key, from: l.id, pin: "" }, t("Zamknij gałąź")); }}>
          <title>{t("Przeciągnij na linię wyżej, aby zamknąć gałąź, albo dodaj cewkę")}</title>
          <path d="M-4 0H12M6 -5L12 0L6 5" /><rect x="-6" y="-9" width="24" height="18" />
        </g>
      {/each}
    {:else}
      {#each pins as p (spotKey(p.spot))}
        <rect
          class="place"
          class:out={p.out}
          role="presentation"
          x={p.x - 8}
          y={p.y - 8}
          width="16"
          height="16"
          onpointerdown={(e) => {
            if (!p.out) return point(e, p.spot);
            e.stopPropagation();
            desk.choose(key, [p.spot.id]);
            drag.press(e, { kind: "wire", sheet: key, from: p.spot.id, pin: "pin" in p.spot ? p.spot.pin : "" }, t("Przewód"));
          }}
        ><title>{p.out ? t("Przeciągnij do wejścia, aby połączyć") : t("Kliknij, a następna instrukcja stanie tutaj")}</title></rect>
      {/each}
    {/if}
    {#each plan.boxes as b (b.id)}
      <rect
        class="part"
        class:chosen={desk.isChosen(key, b.id)}
        data-part={b.id}
        x={b.x}
        y={b.y}
        width={b.width}
        height={b.height}
        role="button"
        tabindex="-1"
        aria-label="{b.part ? nameOf(b.part) : ''} {b.part?.reads?.operand ?? ''}"
        onpointerdown={(e) => press(e, b.id)}
        onpointerenter={() => (hovered = b.id)}
        oncontextmenu={(e) => menu(e, b.id)}
        ondblclick={() => (b.part?.call ? mirror.goTo(b.part.name) : desk.writeFirst())}
      ><title>{b.part ? (known(b.part)?.about ?? b.part.name) : ""}</title></rect>
      {#if b.note && known(b.part!)?.types}
        <rect class="type" role="button" tabindex="-1" aria-label={t("Typ danych: {0}", b.note)} x={b.x + 4} y={b.shape === "compare" ? b.y + 13 : b.y + 18} width={b.width - 8} height="13" onpointerdown={(e) => { press(e, b.id); choose(e, types(b.id), t("Typ danych")); }} />
      {/if}
    {/each}
    {#each fields as f (`${f.part}|${f.pin}|${f.text}`)}
      <rect class="field" data-field="{f.part}|{f.pin}" role="button" tabindex="-1" aria-label={f.text || t("Wpisz zmienną: {0}", f.pin)} x={f.x - 2} y={f.y - 2} width={f.width + 4} height="17" onpointerdown={(e) => pressField(e, f)} ondblclick={() => desk.write(key, f.part, f.pin)} oncontextmenu={(e) => menu(e, f.part, f.pin)}>
        <title>{f.text || `${f.pin}: ${pinType(graph.parts.find((p) => p.id === f.part)!, f.pin)}`}</title>
      </rect>
    {/each}
    {#if marked?.part && !drag.load}
      {#if desk.kinOf(marked.part, ladder).length > 1}
        <path class="corner" role="button" tabindex="-1" aria-label={t("Zamień na inną instrukcję")} d="M{marked.x - 1} {marked.y - 1}h10l-10 10z" onpointerdown={(e) => { e.stopPropagation(); choose(e, kin(marked.id), t("Zamień na")); }} />
      {/if}
      {#if !fixed(marked.part)}
        <g class="cross" role="button" tabindex="-1" aria-label={t("Usuń: {0}", nameOf(marked.part))} transform="translate({marked.x + marked.width - 3} {marked.y - 4})" onpointerdown={(e) => { e.stopPropagation(); desk.choose(key, [marked.id]); desk.remove(); }}>
          <title>{t("Usuń ten element (klawisz Delete)")}</title>
          <rect x="-6" y="-6" width="12" height="12" /><path d="M-3 -3L3 3M3 -3L-3 3" />
        </g>
      {/if}
      {#if known(marked.part)?.more}
        {@const out = known(marked.part)!.more === "out"}
        <g class="star" role="button" tabindex="-1" aria-label={out ? t("Dodaj wyjście") : t("Dodaj wejście")} transform="translate({out ? marked.x + marked.width - 9 : marked.x + 9} {marked.y + marked.height - 6})" onpointerdown={(e) => { e.stopPropagation(); desk.grow(key, marked.id); }}>
          <circle r="6" /><path d="M-3 0H3M0 -3V3" />
        </g>
      {/if}
    {/if}
    {#if cursor}
      <path class="cursor" d={down ? `M${cursor.x} ${cursor.y}v22h16m-5 -4l5 4l-5 4` : `M${cursor.x} ${cursor.y - 8}v16`} />
    {/if}
    {#each possible as p, i (i)}<rect class="aim" class:now={aim === p} x={p.x - (aim === p ? 5 : 3.5)} y={p.y - (aim === p ? 5 : 3.5)} width={aim === p ? 10 : 7} height={aim === p ? 10 : 7} />{/each}
  </GraphSvg>
</div>
{#if faults.length}
  <ul class="faults" aria-label={t("Tego TIA Portal nie przyjmie")}>
    {#each faults.slice(0, 6) as f, i (i)}<li><button type="button" onclick={() => (f.id ? desk.choose(key, [f.id]) : desk.point(key, null))}>{f.text}</button></li>{/each}
    {#if faults.length > 6}<li>{t("i jeszcze {0}", faults.length - 6)}</li>{/if}
  </ul>
{/if}

<style>
  .faults {
    margin: 4px 0 0;
    padding: 0;
    color: var(--cds-text-error);
    font-size: 12px;
    list-style: none;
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
  .paper {
    min-height: 60px;
    overflow-x: auto;
    outline: none;
    user-select: none;
  }
  .paper:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: 2px;
  }
  .paper.aimed {
    background: var(--accent-soft);
  }
  .part,
  .field,
  .place,
  .type,
  .loose rect {
    fill: transparent;
    cursor: pointer;
    outline: none;
  }
  .part {
    cursor: grab;
  }
  .part:hover {
    stroke: var(--accent);
    stroke-dasharray: 3 2;
  }
  .part.chosen {
    fill: color-mix(in srgb, var(--accent) 14%, transparent);
    stroke: var(--accent);
    stroke-width: 1.6;
  }
  .field:hover,
  .type:hover {
    fill: color-mix(in srgb, var(--accent) 12%, transparent);
    stroke: var(--accent);
    stroke-width: 0.8;
  }
  .place:hover {
    fill: color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .place.out {
    cursor: crosshair;
  }
  .line {
    fill: none;
    stroke: transparent;
    stroke-width: 9;
    cursor: pointer;
  }
  .line:hover {
    stroke: color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .loose path {
    fill: none;
    stroke: var(--cds-text-error);
    stroke-width: 1.4;
  }
  .corner {
    fill: var(--accent);
    cursor: pointer;
  }
  .cross {
    cursor: pointer;
  }
  .cross rect {
    fill: var(--red-solid);
  }
  .cross path {
    stroke: var(--cds-text-on-color);
    stroke-width: 1.8;
  }
  .star {
    cursor: pointer;
  }
  .star circle {
    fill: var(--amber);
  }
  .star path {
    stroke: var(--bg-card);
    stroke-width: 1.6;
  }
  .cursor {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.4;
    pointer-events: none;
  }
  .aim {
    fill: var(--green);
    opacity: 0.55;
    pointer-events: none;
  }
  .aim.now {
    opacity: 1;
    stroke: var(--text-strong);
  }
</style>
