<script lang="ts">
  /** A symbol: its drawing, the layers in it, and which of them react to what. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import Dialog from "../../../shared/components/Dialog.svelte";
  import { api } from "../../../shared/ipc/api";
  import { plc } from "../../../shared/stores/plc.svelte";
  import Art, { drawingOf } from "../drawing/Art.svelte";
  import { editor } from "./editor.svelte";
  import { LIBRARY, shownOf, tidy, usedBy } from "../hmi";
  import Rules from "./Rules.svelte";
  import { layersOf, readSvg, withIds, writeSvg } from "../drawing/svg";
  import type { HmiSymbol, Look } from "../types";

  let { symbol, onClose }: { symbol: HmiSymbol; onClose: () => void } = $props();
  let draft = $state.raw<HmiSymbol>(untrack(() => symbol));
  let source = $state<string | null>(null);
  let wrong = $state("");
  let dropped = $state.raw<string[]>([]);
  let layer = $state("");
  /** Rules that the preview shows as fulfilled. */
  let tried = $state.raw<Record<number, boolean>>({});

  const drawing = $derived(drawingOf(draft.svg));
  const layers = $derived("error" in drawing ? [] : layersOf(drawing.art));
  const rules = $derived(draft.rules ?? []);
  const looks = $derived.by(() => {
    const live = rules.map((r, i) => ({ layer: r.layer ?? "", look: r, when: String(i) }));
    const { looks } = shownOf(live, (i) => ({ value: "", holds: !!tried[Number(i)], error: null, missing: [] }), undefined);
    // The chosen layer stands out while nothing else is tried.
    if (layer && !Object.values(tried).some(Boolean)) return new Map<string, Look>([[layer, { blink: true }]]);
    return looks;
  });
  const builtIn = $derived(LIBRARY.some((s) => s.id === draft.id));
  const own = $derived((editor.hmi.symbols ?? []).some((s) => s.id === draft.id));
  const used = $derived(usedBy(editor.hmi, draft.id));

  /** Takes a drawing in; every shape gets a name, so that a rule can find it. */
  function take(text: string, size: boolean) {
    const read = readSvg(text);
    if ("error" in read) return void (wrong = read.error);
    const svg = writeSvg({ ...read, art: withIds(read.art) });
    if (svg.length > 64 * 1024) return void (wrong = t("Rysunek ma {0} kB, a symbol może mieć 64 kB. Uprość go w programie graficznym.", Math.round(svg.length / 1024)));
    wrong = "";
    dropped = read.dropped;
    source = null;
    layer = "";
    const most = 200 / Math.max(read.box.w, read.box.h, 200);
    draft = { ...draft, svg, ...(size ? { w: Math.max(1, Math.round(read.box.w * most)), h: Math.max(1, Math.round(read.box.h * most)) } : {}) };
  }
  async function file(e: Event & { currentTarget: HTMLInputElement }) {
    const chosen = e.currentTarget.files?.[0];
    e.currentTarget.value = "";
    if (chosen) take(await chosen.text(), true);
  }
  async function saveFile() {
    const res = await api.saveTextFile(`${draft.id}.svg`, draft.svg.replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" '));
    if (!res.ok) plc.message = t("Nie zapisano: {0}", res.error);
  }
  function save() {
    if (source !== null) {
      take(source, false);
      if (wrong) return;
    }
    editor.saveSymbol({ ...tidy(draft), svg: draft.svg, w: draft.w, h: draft.h, id: draft.id });
    onClose();
  }
  function params(text: string) {
    draft = { ...draft, params: [...new Set(text.split(/[\s,;]+/).filter((p) => /^\w+$/.test(p)))] };
  }
  const size = (e: Event & { currentTarget: HTMLInputElement }) => Math.min(2000, Math.max(1, e.currentTarget.valueAsNumber || 1));
</script>

<Dialog title={t("Symbol „{0}”", draft.name || draft.id)} subtitle={used > 1 ? t("Zmiana dotyczy {0} elementów na ekranach", used) : builtIn && !own ? t("Symbol wbudowany: zmiana zapisze jego kopię w tym projekcie") : ""} width={980} {onClose}>
  <div class="cols">
    <div class="left">
      <div class="picture"><svg viewBox="-4 -4 {draft.w + 8} {draft.h + 8}"><Art svg={draft.svg} w={draft.w} h={draft.h} {looks} /></svg></div>
      <div class="buttons">
        <label class="tia-btn">{t("Wczytaj plik SVG…")}<input type="file" accept=".svg,image/svg+xml" onchange={file} /></label>
        <button type="button" class="tia-btn" title={t("Do poprawienia na przykład w Inkscape")} onclick={saveFile}>{t("Zapisz SVG…")}</button>
        <button type="button" class="tia-btn" class:active={source !== null} onclick={() => (source = source === null ? draft.svg.replace(/></g, ">\n<") : null)}>{t("Kod SVG")}</button>
      </div>
      {#if wrong}<p class="wrong" role="alert">{wrong}</p>{/if}
      {#if dropped.length}<p class="note">{t("Pominięto to, czego symbol nie może mieć: {0}.", dropped.join(", "))}</p>{/if}
      {#if source !== null}
        <textarea aria-label={t("Kod SVG")} spellcheck="false" bind:value={source}></textarea>
        <button type="button" class="tia-btn" onclick={() => take(source ?? "", false)}>{t("Zastosuj kod")}</button>
      {/if}
      <h4>{t("Warstwy")}</h4>
      <div class="layers" role="listbox" aria-label={t("Warstwy rysunku")}>
        {#each layers as l, n (n)}
          <button type="button" role="option" aria-selected={layer === l.id} class:active={layer === l.id} style:padding-left="{8 + l.depth * 14}px" onclick={() => ((layer = layer === l.id ? "" : l.id), (tried = {}))}>
            {l.id} <i>{l.tag}</i>{#if rules.some((r) => r.layer === l.id)}<b title={t("Ta warstwa ma regułę")}>●</b>{/if}
          </button>
        {:else}<p class="note">{t("Rysunek nie ma nazwanych części. Wczytaj go jeszcze raz przez „Kod SVG” i „Zastosuj kod”, a dostaną nazwy.")}</p>{/each}
      </div>
    </div>
    <div class="right">
      <label>{t("Nazwa")}<input type="text" value={draft.name ?? ""} onchange={(e) => (draft = { ...draft, name: e.currentTarget.value })} /></label>
      <div class="pair">
        <label>{t("Szerokość")}<input type="number" min="1" value={draft.w} onchange={(e) => (draft = { ...draft, w: size(e) })} /></label>
        <label>{t("Wysokość")}<input type="number" min="1" value={draft.h} onchange={(e) => (draft = { ...draft, h: size(e) })} /></label>
      </div>
      <label>{t("Parametry")}<input type="text" placeholder={t("on, fault")} value={(draft.params ?? []).join(", ")} onchange={(e) => params(e.currentTarget.value)} /></label>
      <p class="note">{t("Parametr to miejsce na bit, które każdy element wypełnia sam. W regule pisze się go w nawiasach:")} <code>{t("{on}")}</code>{t(". Zmienna wpisana wprost działa we wszystkich elementach tak samo.")}</p>
      <h4>{t("Reguły")}</h4>
      <Rules {rules} {layers} {layer} drive params={draft.params ?? []} onchange={(rules) => (draft = { ...draft, rules })} />
      {#if rules.length}
        <div class="try">{t("Wypróbuj:")} {#each rules as _, i (i)}<label><input type="checkbox" checked={!!tried[i]} onchange={(e) => (tried = { ...tried, [i]: e.currentTarget.checked })} /> {i + 1}</label>{/each}</div>
      {/if}
    </div>
  </div>
  {#snippet footer()}
    {#if own && (builtIn || !used)}<button type="button" class="tia-btn" onclick={() => (editor.removeSymbol(draft.id), onClose())}>{builtIn ? t("Przywróć wbudowany") : t("Usuń symbol")}</button>{/if}
    <button type="button" class="tia-btn" onclick={onClose}>{t("Anuluj")}</button>
    <button type="button" class="tia-btn tia-btn-primary" onclick={save}>{t("Zapisz symbol")}</button>
  {/snippet}
</Dialog>

<style>
  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 18px;
    max-height: 66vh;
    font-size: 12px;
  }
  .left,
  .right {
    min-width: 0;
    padding: 2px;
    overflow-y: auto;
  }
  .right {
    display: grid;
    gap: 8px;
    align-content: start;
  }
  .right > label,
  .pair label {
    display: grid;
    gap: 2px;
    color: var(--text-muted);
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .picture {
    border: 1px solid var(--border);
    border-radius: 6px;
    background: #eef1f4;
  }
  .picture svg {
    display: block;
    width: 100%;
    height: 200px;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 8px 0;
  }
  .buttons input {
    display: none;
  }
  textarea {
    width: 100%;
    height: 160px;
    font-family: var(--font-mono);
    font-size: 11px;
  }
  h4 {
    margin: 10px 0 4px;
    font-size: 12px;
  }
  .layers {
    display: grid;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
  .layers button {
    display: flex;
    gap: 8px;
    padding: 4px 8px;
    border: 0;
    background: var(--bg-card);
    font-family: var(--font-mono);
    font-size: 11.5px;
    text-align: left;
    cursor: pointer;
  }
  .layers button:hover {
    background: var(--bg-hover);
  }
  .layers button.active {
    background: var(--bg-active);
  }
  .layers i {
    color: var(--text-muted);
    font-style: normal;
  }
  .layers b {
    margin-left: auto;
    color: var(--accent);
  }
  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: 11px;
    line-height: 1.45;
  }
  .wrong {
    color: var(--red-text);
  }
  .try {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    color: var(--text-muted);
  }
</style>
