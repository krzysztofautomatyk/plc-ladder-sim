<script lang="ts">
  /** Signals that are on no screen yet; one drags them onto the drawing. */
  import { t } from "../../../shared/i18n/index.svelte";
  import type { S7Signal } from "../../../shared/types/s7";
  import { editor } from "./editor.svelte";
  import { byDevice, matching, plain } from "../signals";
  import { signs } from "../drawing/signs.svelte";

  const MOST = 60;
  let search = $state("");
  let ghost = $state<{ text: string; x: number; y: number } | null>(null);
  let held: { signals: S7Signal[]; label: string; from: [number, number] } | null = null;
  const groups = $derived(byDevice(matching(signs.missing, search)));

  function down(e: PointerEvent & { currentTarget: HTMLElement }, signals: S7Signal[], label: string) {
    if (e.button) return;
    held = { signals, label, from: [e.clientX, e.clientY] };
    e.currentTarget.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!held || (!ghost && Math.hypot(e.clientX - held.from[0], e.clientY - held.from[1]) < 5)) return;
    ghost = { text: `${held.label}: ${held.signals.length}`, x: e.clientX, y: e.clientY };
  }
  function up(e: PointerEvent) {
    if (held && ghost) signs.drop(held.signals, held.label, e.clientX, e.clientY);
    held = null;
    ghost = null;
  }
  /** Without a mouse: into the middle of what one sees. */
  function key(e: KeyboardEvent, signals: S7Signal[], label: string) {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    const box = editor.svg?.parentElement?.getBoundingClientRect();
    if (box) signs.drop(signals, label, box.left + box.width / 2, box.top + box.height / 2);
  }
  const handlers = (signals: S7Signal[], label: string) => ({
    onpointerdown: (e: PointerEvent & { currentTarget: HTMLElement }) => down(e, signals, label),
    onpointermove: move,
    onpointerup: up,
    onpointercancel: () => ((held = null), (ghost = null)),
    onkeydown: (e: KeyboardEvent) => key(e, signals, label),
  });
</script>

<div class="tray">
<h4>{t("Bez miejsca ({0})", signs.missing.length)}</h4>
{#if signs.missing.length}
  <p>{t("Przeciągnij urządzenie albo pojedynczy sygnał na rysunek. Upuszczony na grupie dołącza do niej.")}</p>
  <input type="search" placeholder={t("Szukaj…")} aria-label={t("Szukaj sygnału bez miejsca")} bind:value={search} />
  <div class="list">
    {#each groups.slice(0, MOST) as g (g.name)}
      <details>
        <summary><button type="button" title={t("Przeciągnij na rysunek")} {...handlers(g.signals, g.name)}>{g.name} <b>{g.signals.length}</b></button></summary>
        {#each g.signals.slice(0, 100) as s (s.name)}<button type="button" title={`${s.address} ${s.comment}`} {...handlers([s], g.name)}>{plain(s.name)}</button>{/each}
      </details>
    {/each}
    {#if groups.length > MOST}<p>{t("i {0} dalszych; zawęź wyszukiwaniem.", groups.length - MOST)}</p>{/if}
  </div>
{:else if signs.all.length}<p>{t("Wszystkie sygnały mają miejsce na rysunku.")}</p>{/if}
</div>
{#if ghost}<div class="ghost" style:left="{ghost.x + 10}px" style:top="{ghost.y + 10}px">{ghost.text}</div>{/if}

<style>
  /* A frame of its own: in the grid around it the list would shrink to nothing. */
  .tray {
    margin-bottom: 8px;
  }
  .tray input {
    margin: 4px 0;
  }
  h4 {
    margin: 4px 0 2px;
    font-size: 12px;
  }
  p {
    margin: 0;
    color: var(--text-muted);
    font-size: 11px;
    line-height: 1.4;
  }
  input {
    width: 100%;
  }
  .list {
    display: grid;
    gap: 2px;
    max-height: 300px;
    overflow-y: auto;
  }
  summary {
    display: flex;
    gap: 4px;
    align-items: center;
    cursor: pointer;
  }
  summary::before {
    content: "▸";
    width: 10px;
  }
  details[open] > summary::before {
    content: "▾";
  }
  button {
    flex: 1;
    width: 100%;
    padding: 3px 6px;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg-card);
    font-size: 11px;
    text-align: left;
    text-overflow: ellipsis;
    cursor: grab;
    touch-action: none;
  }
  details > button {
    width: calc(100% - 14px);
    margin: 2px 0 0 14px;
  }
  button:hover {
    border-color: var(--accent);
  }
  .ghost {
    position: fixed;
    z-index: 50;
    padding: 3px 8px;
    border-radius: 5px;
    background: var(--accent);
    color: #fff;
    font-size: 11.5px;
    pointer-events: none;
  }
</style>
