<script lang="ts">
  /** SCL and STL as in a code editor: colours, names at the caret, faults under the line, keys for lines. */
  import { tick } from "svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import { isMod, withMod } from "../../../shared/lib/keys";
  import { scrollerOf } from "../../../shared/lib/scroller";
  import { keymap } from "../../../shared/stores/keymap.svelte";
  import type { MirrorItem } from "../../../shared/types/mirror";
  import { mirror } from "../../mirror/mirror.svelte";
  import { s7 } from "../../sim7/s7.svelte";
  import { offers, type Scope } from "../model/operands";
  import { drag, type Load } from "../desk/drag.svelte";
  import { linesOf, operandAt, type Code } from "./codeText";
  import FindBar from "./FindBar.svelte";
  import { fold, lineNumbers, opened, ranges, signIn, toView, unfold, unfolded, type Folds } from "./fold";
  import FoldMarks from "./FoldMarks.svelte";
  import LiveValue from "./LiveValue.svelte";
  import { lint } from "./lint";
  import { deleteLines, duplicateLines, goToLine, indent, lineAt, moveLines, newLine, outdent, toggleComment, formatStl, type Sel } from "./textEdit";
  import { SCL_FUNCTIONS, SCL_WORDS, SNIPPETS, STL } from "./words";

  let { text: whole, language, scope, change, undo, redo, call }: {
    text: string;
    language: string;
    scope: () => Scope;
    change: (text: string, kind?: string) => void;
    undo?: () => void;
    redo?: () => void;
    /** The call of a block with all its parameters, written out. */
    call?: (item: MirrorItem, language: Code) => Promise<string> | string;
  } = $props();

  const uid = $props.id();
  const code = $derived<Code>(language === "STL" ? "STL" : "SCL");
  const ROW = 21;
  let root = $state<HTMLDivElement>();
  let area = $state<HTMLTextAreaElement>();
  let caret = $state({ from: 0, to: 0 });
  // The field has the text without what is folded. A text that came from elsewhere, as by undo, is shown in full.
  let last = $state.raw<{ view: string; folds: Folds }>({ view: "", folds: new Map() });
  const mine = $derived(last.folds.size > 0 && unfolded(last.view, last.folds) === whole);
  const text = $derived(mine ? last.view : whole);
  const folds = $derived<Folds>(mine ? last.folds : new Map());
  function edit(view: string, kind?: string) {
    const next = unfolded(view, folds);
    last = { view, folds };
    if (next !== whole) change(next, kind);
  }
  let letter = $state(8.4);
  const lines = $derived(linesOf(text, code));
  const longest = $derived(Math.max(40, ...text.split("\n").map((l) => l.length)) + 4);

  // Only the lines in sight are drawn: a block can have thousands.
  let seen = $state({ first: 0, last: 80 });
  function look() {
    if (!root) return;
    const { top } = root.getBoundingClientRect();
    const first = Math.max(0, Math.floor(-top / ROW) - 20);
    const last = Math.ceil((window.innerHeight - top) / ROW) + 20;
    if (first !== seen.first || last !== seen.last) seen = { first, last };
  }
  $effect(() => {
    void lines.length;
    look();
  });
  const shown = $derived(lines.slice(seen.first, seen.last).map((pieces, i) => ({ pieces, n: seen.first + i })));

  // The check waits until one stops for a moment.
  let still = $state.raw("");
  $effect(() => {
    const now = whole;
    const wait = setTimeout(() => (still = now), 250);
    return () => clearTimeout(wait);
  });
  // It goes again when a block has come whose members are asked for.
  const faults = $derived(lint(still, code, scope()));
  const byLine = $derived.by(() => {
    const all = new Map<number, typeof faults>();
    const at = toView(text, folds);
    for (const f of faults) {
      const from = at(f.from);
      const line = folds.size ? lineAt(text, from) : f.line;
      all.set(line, [...(all.get(line) ?? []), { ...f, from, to: Math.max(from + 1, at(f.to)) }]);
    }
    return all;
  });
  const first = $derived(faults.find((f) => !f.mild));
  const hard = $derived(faults.filter((f) => !f.mild).length);
  const lineStart = $derived.by(() => {
    const starts = [0];
    for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) starts.push(i + 1);
    return starts;
  });
  const row = $derived(lineAt(text, caret.to));
  const numbers = $derived(lineNumbers(text, folds));

  // -- folding ---------------------------------------------------------------------
  const parts = $derived(code === "SCL" ? ranges(text) : []);
  const marks = $derived.by(() => {
    const rows = text.split("\n");
    const all = new Map(parts.map((p) => [p.first, { line: p.first, number: numbers[p.first]!, folded: false }]));
    if (folds.size) rows.forEach((line, i) => signIn(line, folds) && all.set(i, { line: i, number: numbers[i]!, folded: true }));
    return [...all.values()].filter((m) => m.line >= seen.first && m.line < seen.last);
  });
  function turn(line: number, open?: boolean) {
    const sign = signIn(text.split("\n")[line] ?? "", folds);
    if (sign && open !== false) last = unfold(text, sign, folds);
    else if (!open) {
      const part = parts.find((p) => p.first === line) ?? parts.findLast((p) => p.first <= line && line <= p.last);
      if (!part) return;
      last = fold(text, part, folds);
      const end = (lineStart[part.first + 1] ?? text.length + 1) - 1;
      void put({ text: last.view, from: Math.min(caret.from, end), to: Math.min(caret.from, end) });
    }
  }
  /** For commands on whole lines: they take what is folded along. */
  function full(): Sel {
    const sel = now();
    const { view, from, to } = opened(sel.text, sel.from, sel.to, folds);
    return { text: view, from, to };
  }
  function copied(e: ClipboardEvent) {
    const { from, to } = now();
    if (from === to || !signIn(text.slice(from, to), folds)) return;
    e.preventDefault();
    e.clipboardData?.setData("text/plain", unfolded(text.slice(from, to), folds));
    if (e.type === "cut") void put({ text: text.slice(0, from) + text.slice(to), from, to: from });
  }

  // -- the value of what the mouse or the caret is on --------------------------------
  let over = $state<{ name: string; left: number; top: number } | null>(null);
  const atCaret = $derived(operandAt(lines[row - 1] ?? [], caret.to - (lineStart[row - 1] ?? 0)));
  function point(e: PointerEvent & { currentTarget: HTMLTextAreaElement }) {
    if (!s7.on) return void (over = null);
    const box = e.currentTarget.getBoundingClientRect();
    const line = Math.floor((e.clientY - box.top) / ROW);
    const found = operandAt(lines[line] ?? [], (e.clientX - box.left) / letter);
    if (!found) over = null;
    else if (over?.name !== found.name || over.top !== (line + 1) * ROW) over = { name: found.name, left: found.from * letter, top: (line + 1) * ROW };
  }

  const now = (): Sel => ({ text: area!.value, from: area!.selectionStart, to: area!.selectionEnd });
  const kept = () => (caret = { from: area!.selectionStart, to: area!.selectionEnd });
  async function put(next: Sel, kind = "") {
    if (next.text !== text) edit(next.text, kind);
    await tick();
    area?.setSelectionRange(next.from, next.to);
    kept();
  }

  // -- names at the caret ----------------------------------------------------------
  let asked = $state(false);
  let at = $state(0);
  interface Row {
    text: string;
    note: string;
    item?: MirrorItem;
  }
  const word = $derived.by(() => {
    if (caret.from !== caret.to) return "";
    const line = text.slice(text.lastIndexOf("\n", caret.to - 1) + 1, caret.to);
    if (/^[^"']*\/\//.test(line)) return "";
    return line.match(/(?:#?(?:"[^"]*"?|[\p{L}\d_[\]%])+(?:\.(?:"[^"]*"?|[\p{L}\d_[\]%]*))*)$/u)?.[0] ?? "";
  });
  const found = $derived.by<Row[]>(() => {
    if (!asked) return [];
    const wanted = word.toLowerCase().replace(/^["#]/, "");
    if (!wanted && !/^["#]/.test(word)) return [];
    const line = text.slice(text.lastIndexOf("\n", caret.to - 1) + 1, caret.to - word.length);
    const rows: Row[] = [];
    const first = code === "STL" && /^\s*(?:[\p{L}\d_]+:\s*)?$/u.test(line);
    if (first) for (const [op, [, about]] of STL()) if (op.toLowerCase().startsWith(wanted)) rows.push({ text: op, note: about });
    if (code === "SCL" && !/["#.]/.test(word)) for (const w of [...SCL_WORDS, ...SCL_FUNCTIONS]) if (w.toLowerCase().startsWith(wanted) && wanted.length > 1) rows.push({ text: w, note: "" });
    if (!first) {
      for (const o of offers(word, "", scope(), 12)) rows.push({ text: o.text, note: `${o.type} ${o.note}` });
      if (!word.includes(".") && !word.startsWith("#")) {
        for (const item of mirror.byName.values()) {
          if (rows.length > 24) break;
          if (["FB", "FC"].includes(item.class ?? "") && item.name.toLowerCase().includes(wanted)) rows.push({ text: `"${item.name}"`, note: item.class!, item });
        }
      }
    }
    return rows.filter((r) => r.text !== word).slice(0, 14);
  });
  const popup = $derived.by(() => {
    const line = lineAt(text, caret.to);
    const column = caret.to - lineStart[line - 1]! - word.length;
    return { left: column * letter, top: line * ROW };
  });
  async function complete(r: Row) {
    let fresh = r.text;
    const before = text.slice(0, caret.to - word.length);
    if (r.item && call) fresh = (await call(r.item, code)).replace(/^CALL +/, /CALL\s+$/i.test(before) ? "" : "$&");
    const start = caret.to - word.length;
    asked = fresh.endsWith(".");
    const mark = fresh.indexOf("§");
    await put({ text: text.slice(0, start) + fresh.replace("§", "") + text.slice(caret.to), from: start + (mark < 0 ? fresh.length : mark), to: start + (mark < 0 ? fresh.length : mark) });
  }

  function snippet(body: string) {
    const { from, to } = now();
    const start = text.lastIndexOf("\n", from - 1) + 1;
    const pad = /^\s*/.exec(text.slice(start, from))![0];
    const fresh = body.replaceAll("\n", `\n${pad}`);
    const mark = fresh.indexOf("§");
    area!.focus();
    void put({ text: text.slice(0, from) + fresh.replace("§", "") + text.slice(to), from: from + mark, to: from + mark });
  }

  // -- keys ------------------------------------------------------------------------
  let finding = $state<"" | "find" | "line">("");
  /** Tab writes, so Escape before it lets one leave the field. */
  let leaving = false;
  function key(e: KeyboardEvent) {
    const stop = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    const pressed = keymap.pressed(e);
    if (pressed === "undo" && undo) return stop(), undo();
    if (pressed === "redo" && redo) return stop(), redo();
    if (found.length && !isMod(e)) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        at = (at + (e.key === "ArrowDown" ? 1 : found.length - 1)) % found.length;
        return stop();
      }
      if (e.key === "Tab" || (e.key === "Enter" && at > 0)) return stop(), void complete(found[at]!);
      if (e.key === "Escape") return stop(), void (asked = false);
    }
    const mod = isMod(e);
    const k = e.key.toLowerCase();
    if (e.key === "Enter" && !mod) return stop(), (asked = false), void put(newLine(now(), code, scope()));
    if (e.key === "Tab" && !leaving) return stop(), void put(e.shiftKey ? outdent(full()) : indent(caret.from === caret.to ? now() : full()));
    if (e.altKey && !mod && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      const by = e.key === "ArrowUp" ? -1 : 1;
      return stop(), void put(e.shiftKey ? duplicateLines(now(), by) : moveLines(now(), by));
    }
    if (mod && !e.altKey) {
      if (k === "/") return stop(), void put(toggleComment(full()));
      if (e.shiftKey && (k === "y" || k === "u")) return stop(), void put(toggleComment(full(), k === "y"));
      if (code === "SCL" && k === "r") return stop(), void put(e.shiftKey ? outdent(full()) : indent(caret.from === caret.to ? now() : full()));
      if (e.key === " " || k === "i") return stop(), kept(), (at = 0), void (asked = true);
      if (e.shiftKey && k === "k") return stop(), void put(deleteLines(now()));
      if (k === "d" && !e.shiftKey) return stop(), void put(duplicateLines(now(), 1));
      if (k === "f" || k === "h") return stop(), void (finding = "find");
      if (k === "g") return stop(), void (finding = "line");
    }
    if (mod && e.shiftKey && (e.code === "BracketLeft" || e.code === "BracketRight")) return stop(), turn(row - 1, e.code === "BracketRight");
    // What is folded does not go away with one key.
    if ((e.key === "Backspace" || e.key === "Delete") && folds.size && area!.selectionStart === area!.selectionEnd) {
      const place = area!.selectionStart - (e.key === "Backspace" ? 1 : 0);
      if (folds.has(text[place] ?? "")) return stop(), turn(lineAt(text, place) - 1, true);
    }
    leaving = e.key === "Escape";
  }
  function typed(e: Event & { currentTarget: HTMLTextAreaElement }) {
    kept();
    at = 0;
    asked = true;
    edit(e.currentTarget.value, "text");
  }
  function left() {
    asked = false;
    if (code !== "STL") return;
    const names = scope();
    const next = text.split("\n").map((l) => formatStl(l, names)).join("\n");
    if (next !== text) edit(next, "text");
  }
  /** Places of the whole text: what is folded there opens. */
  async function show(start: number, end: number) {
    const place = toView(text, folds);
    let [from, to] = [place(start), place(end)];
    if (folds.has(text[from] ?? "")) {
      last = { view: whole, folds: new Map() };
      [from, to] = [start, end];
      await tick();
    }
    area!.focus({ preventScroll: true });
    area!.setSelectionRange(from, to);
    kept();
    await tick();
    const { top } = root!.getBoundingClientRect();
    const y = top + lineAt(text, from) * ROW;
    if (y < 120 || y > window.innerHeight - 80) scrollerOf(root).scrollBy(0, y - window.innerHeight / 2);
  }

  const target = {
    over: (load: Load) => load.kind === "operand" || load.kind === "block",
    leave() {},
    async drop(load: Load) {
      let fresh = load.kind === "operand" ? load.text : "";
      if (load.kind === "block") {
        await mirror.load(load.id);
        const item = mirror.item(load.id);
        if (item) fresh = call ? (await call(item, code)).replace("§", "") : `"${item.name}"`;
      }
      const { from, to } = now();
      area!.focus();
      void put({ text: text.slice(0, from) + fresh + text.slice(to), from: from + fresh.length, to: from + fresh.length });
    },
  };
  const measure = (node: HTMLElement) => void (letter = node.getBoundingClientRect().width / 20 || 8.4);
</script>

<svelte:window onscrollcapture={look} onresize={look} />

<div class="code" bind:this={root} use:drag.take={target}>
  <span class="ruler" use:measure aria-hidden="true">00000000000000000000</span>
  {#if code === "SCL"}
    <div class="snippets" role="toolbar" aria-label={t("Wzory kodu")}>
      {#each SNIPPETS as [name, body] (name)}<button type="button" onclick={() => snippet(body)}>{name}</button>{/each}
    </div>
  {/if}
  {#if finding}
    <FindBar text={whole} mode={finding} close={() => ((finding = ""), area?.focus())} {show} line={(n) => { const p = goToLine(whole, n); void show(p.from, p.from); finding = ""; }} replace={(next) => change(next)} />
  {/if}
  <div class="page" style:height="{Math.max(lines.length, 4) * ROW}px">
    <div class="numbers" aria-hidden="true">
      {#each shown as { n } (n)}<span class:bad={byLine.get(n + 1)?.some((f) => !f.mild)} class:mild={byLine.has(n + 1)} class:here={n + 1 === row} style:top="{n * ROW}px">{numbers[n]}</span>{/each}
    </div>
    {#if code === "SCL"}<FoldMarks {marks} row={ROW} toggle={turn} />{/if}
    <div class="scroll">
      <div class="sheet" style:width="max(100%, {longest}ch)">
        <div class="here" style:top="{(row - 1) * ROW}px"></div>
        <pre aria-hidden="true">{#each shown as { pieces, n } (n)}<div class="row" style:top="{n * ROW}px">{#each pieces as p, i (i)}<span class="k-{p.kind}">{folds.size ? [...p.text].map((c) => (folds.has(c) ? " ⋯" : c)).join("") : p.text}</span>{/each}{#each byLine.get(n + 1) ?? [] as f, i (i)}<i class:mild={f.mild} style:left="{f.from - lineStart[n]!}ch" style:width="{Math.max(1, Math.min(f.to, lineStart[n + 1] ?? text.length + 1) - f.from)}ch"></i>{/each}</div>{/each}</pre>
        <textarea
          bind:this={area}
          aria-label={t("Kod")}
          aria-describedby="{uid}-help"
          aria-autocomplete="list"
          aria-controls={found.length ? `${uid}-names` : undefined}
          aria-activedescendant={found[at] ? `${uid}-${at}` : undefined}
          aria-invalid={hard > 0}
          spellcheck="false"
          autocapitalize="off"
          autocomplete="off"
          wrap="off"
          value={text}
          oninput={typed}
          onclick={() => (kept(), (asked = false))}
          onkeyup={kept}
          onselect={kept}
          onblur={left}
          oncopy={copied}
          oncut={copied}
          onpointermove={point}
          onpointerleave={() => (over = null)}
          onkeydown={key}
        ></textarea>
        {#if over && !found.length}<div class="tip" style:left="{over.left}px" style:top="{over.top}px"><LiveValue name={over.name} /></div>{/if}
        {#if found.length}
          <ul class="names" id="{uid}-names" role="listbox" aria-label={t("Podpowiedzi")} style:left="{popup.left}px" style:top="{popup.top}px">
            {#each found as r, i (`${r.text}|${i}`)}
              <li id="{uid}-{i}" role="option" aria-selected={i === at} class:on={i === at} onpointerdown={(e) => { e.preventDefault(); void complete(r); }}><span>{r.text}</span><small>{r.note}</small></li>
            {/each}
          </ul>
        {/if}
      </div>
    </div>
  </div>
  <p class="sr-only" id="{uid}-help">{t("Tab wstawia wcięcie. Aby wyjść z pola klawiszem Tab, naciśnij przedtem Escape.")} {code === "SCL" ? t("{0} zwija część kodu, {1} ją rozwija.", withMod("Shift+["), withMod("Shift+]")) : ""}</p>
  <div class="sr-only" role="status">{hard ? t("Błędy w kodzie: {0}. Pierwszy w wierszu {1}: {2}", hard, first!.line, first!.text) : ""}</div>
  <div class="foot">
    <button type="button" onclick={() => (finding = finding === "find" ? "" : "find")}>{t("Znajdź i zamień")} <kbd>{withMod("F")}</kbd></button>
    <span>{t("Wiersz {0} z {1}", numbers[row - 1] ?? row, whole.split("\n").length)}</span>
    {#if s7.on && atCaret}<span><LiveValue name={atCaret.name} /></span>{/if}
    {#if faults.length}
      <ul class="faults">
        {#each faults.slice(0, 6) as f, i (i)}<li class:mild={f.mild}><button type="button" onclick={() => void show(f.from, f.to)}>{f.line}: {f.text}</button></li>{/each}
        {#if faults.length > 6}<li>{t("i jeszcze {0}", faults.length - 6)}</li>{/if}
      </ul>
    {/if}
    {#if !hard}<span class="fine">{t("Składnia w porządku")}</span>{/if}
  </div>
</div>

<style>
  .code {
    position: relative;
    font-family: var(--font-mono);
    font-size: 14px;
    line-height: 21px;
  }
  .ruler {
    position: absolute;
    visibility: hidden;
  }
  .snippets {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-bottom: 8px;
  }
  .snippets button {
    padding: 1px 8px;
    border: 1px solid var(--border);
    background: var(--bg-card-2);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .snippets button:hover {
    border-color: var(--accent);
  }
  .page {
    position: relative;
    display: flex;
  }
  .numbers {
    position: relative;
    flex: none;
    width: 46px;
    border-right: 1px solid var(--border);
    color: var(--text-faint);
    user-select: none;
  }
  .numbers span {
    position: absolute;
    right: 8px;
  }
  .numbers .here {
    color: var(--text-strong);
    font-weight: 600;
  }
  .numbers .mild {
    color: var(--amber-text);
  }
  .numbers .bad {
    color: var(--cds-text-error);
    font-weight: 600;
  }
  .scroll {
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    overflow-y: visible;
  }
  .sheet {
    position: relative;
    height: 100%;
    margin-left: 8px;
  }
  .sheet > .here {
    position: absolute;
    right: 0;
    left: 0;
    height: 21px;
    background: var(--bg-hover);
    opacity: 0.5;
  }
  pre {
    position: absolute;
    inset: 0;
    margin: 0;
    font: inherit;
  }
  .row {
    position: absolute;
    height: 21px;
    white-space: pre;
  }
  .row i {
    position: absolute;
    bottom: 0;
    height: 3px;
    border-bottom: 2px dotted var(--red);
  }
  .row i.mild {
    border-color: var(--amber);
  }
  /* The text is drawn under it: no state may give it a background. */
  .sheet textarea,
  .sheet textarea:hover:not(:disabled) {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    outline: none;
    resize: none;
    overflow: hidden;
    background: transparent;
    color: transparent;
    caret-color: var(--text-strong);
    font: inherit;
    letter-spacing: inherit;
    white-space: pre;
  }
  .k-word {
    color: var(--accent-text);
    font-weight: 600;
  }
  .k-comment {
    color: var(--green-text);
  }
  .k-text,
  .k-number {
    color: var(--purple);
  }
  .k-local {
    color: var(--text-strong);
  }
  .k-global {
    color: var(--amber-text);
  }
  .k-bad {
    color: var(--cds-text-error);
  }
  .tip {
    position: absolute;
    z-index: 4;
    padding: 1px 8px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
    white-space: nowrap;
    pointer-events: none;
  }
  .names {
    position: absolute;
    z-index: 5;
    min-width: 240px;
    max-width: 460px;
    margin: 0;
    padding: 0;
    border: 1px solid var(--accent);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
    list-style: none;
  }
  .names li {
    display: flex;
    gap: 12px;
    justify-content: space-between;
    padding: 1px 8px;
    cursor: pointer;
  }
  .names li:hover,
  .names .on {
    background: var(--accent-soft);
  }
  small {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    align-items: baseline;
    margin-top: 8px;
    padding-top: 4px;
    border-top: 1px solid var(--border-subtle);
    color: var(--text-muted);
    font-family: var(--font-ui);
    font-size: 12px;
  }
  .foot button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .foot button:hover {
    text-decoration: underline;
  }
  .faults {
    display: grid;
    flex-basis: 100%;
    order: 3;
    margin: 0;
    padding: 0;
    color: var(--cds-text-error);
    list-style: none;
  }
  .faults .mild {
    color: var(--amber-text);
  }
  .fine {
    color: var(--green-text);
  }
</style>
