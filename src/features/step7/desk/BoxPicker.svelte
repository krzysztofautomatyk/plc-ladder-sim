<script lang="ts">
  /** The empty box: one types what it is. An instruction or a block of the project takes its place. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { callPart } from "../model/edit";
  import type { Instruction } from "../model/instructions";
  import { mirror } from "../../mirror/mirror.svelte";
  import type { Desk } from "./desk.svelte";
  import { blocks, instructions } from "./palette";

  let { desk }: { desk: Desk } = $props();
  const picker = $derived(desk.picker!);
  let text = $state("");
  let at = $state(0);
  const ladder = $derived(desk.sheet(picker.sheet)?.ladder() ?? false);
  type Row = { title: string; about: string; what?: Instruction; id?: number };
  const rows = $derived<Row[]>([
    ...instructions(ladder, text).map((i) => ({ title: i.title, about: i.about, what: i })),
    ...(text.trim() ? blocks(text, 20) : []).map((b) => ({ title: b.name, about: `${b.class}${b.number}`, id: b.id })),
  ].slice(0, 60));

  async function take(row: Row | undefined) {
    const { sheet, spot } = picker;
    desk.picker = null;
    if (!row) return desk.giveUp();
    if (row.what) return void desk.insert(row.what, spot, sheet);
    await mirror.load(row.id!);
    const item = mirror.item(row.id!);
    const target = desk.sheet(sheet);
    if (item && target) void desk.put(target, callPart(target.graph(), item), spot);
  }
  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "ArrowDown") at = Math.min(at + 1, rows.length - 1);
    else if (e.key === "ArrowUp") at = Math.max(at - 1, 0);
    else if (e.key === "Enter" || e.key === "Tab") void take(rows[at]);
    else if (e.key === "Escape") desk.giveUp();
    else return;
    e.preventDefault();
  }
  const start = (node: HTMLInputElement) => node.focus({ preventScroll: true });
  const seen = (node: HTMLElement, on: boolean) => ({ update: (now: boolean) => now && node.scrollIntoView({ block: "nearest" }), destroy() {}, on });
</script>

<div class="picker" style:left="{Math.max(8, Math.min(picker.x, window.innerWidth - 340))}px" style:top="{Math.min(picker.y, window.innerHeight - 320)}px">
  <input use:start bind:value={text} oninput={() => (at = 0)} {onkeydown} onblur={() => (desk.picker = null)} placeholder={t("Instrukcja albo blok…")} aria-label={t("Szukaj instrukcji")} role="combobox" aria-expanded="true" aria-controls="box-rows" aria-autocomplete="list" aria-activedescendant={rows[at] ? `box-row-${at}` : undefined} spellcheck="false" autocomplete="off" />
  <ul id="box-rows" role="listbox" aria-label={t("Instrukcje")}>
    {#each rows as row, i (i)}
      <li id="box-row-{i}" role="option" aria-selected={i === at} class:on={i === at} use:seen={i === at} onpointerdown={(e) => { e.preventDefault(); void take(row); }}><b>{row.title}</b> <small>{row.about}</small></li>
    {/each}
  </ul>
</div>

<style>
  .picker {
    position: fixed;
    z-index: 40;
    width: 330px;
    border: 1px solid var(--accent);
    background: var(--bg-card);
    box-shadow: var(--shadow-lg);
    font-size: 14px;
  }
  input {
    width: 100%;
  }
  ul {
    max-height: 270px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  li {
    padding: 4px 8px;
    cursor: pointer;
  }
  li:hover,
  li.on {
    background: var(--accent-soft);
  }
  small {
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
