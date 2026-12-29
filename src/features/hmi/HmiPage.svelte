<script lang="ts">
  /** The visualization of the project: watched and used, or changed. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { withMod } from "../../shared/lib/keys";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { s7 } from "../sim7/s7.svelte";
  import { scene } from "../sim7/scene.svelte";
  import Art from "./drawing/Art.svelte";
  import Canvas from "./drawing/Canvas.svelte";
  import { editor } from "./editor/editor.svelte";
  import { freeId, parseHmi } from "./hmi";
  import Inspector from "./editor/Inspector.svelte";
  import OfferBar from "./OfferBar.svelte";
  import { exportScene, importScene, unusable } from "./sceneFiles";
  import Layers from "./editor/Layers.svelte";
  import SignalPanel from "./editor/SignalPanel.svelte";
  import { sets } from "./editor/sets.svelte";
  import SetView from "./editor/SetView.svelte";
  import { groupedSymbols, ICONS, SIGNS } from "./drawing/libraryGroups";
  import { signs } from "./drawing/signs.svelte";
  import SymbolDialog from "./editor/SymbolDialog.svelte";
  import Tray from "./editor/Tray.svelte";
  import type { HmiSymbol, Look } from "./types";

  $effect(() => void signs.follow(mirror.id));
  // Somebody chooses something else on the drawing: its fields take the place of the set.
  $effect(() => {
    const { one } = editor;
    if (editor.editing && one && !(one.action?.do === "apply" && one.action.to === signs.set)) signs.set = "";
  });
  const ZOOMS = [0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3];
  let open = $state<string | null>(null);
  let fresh = $state.raw<HmiSymbol | null>(null);
  let json = $state<string | null>(null);
  let wrong = $state("");
  let search = $state("");
  const NONE = new Map<string, Look>();
  const shown = $derived(fresh ?? (open === null ? null : (editor.symbols.get(open) ?? null)));
  const { editing } = $derived(editor);

  async function addScreen() {
    const name = await dialogs.prompt({ title: t("Nowy ekran"), label: t("Nazwa"), value: `Ekran ${editor.screens.length + 1}`, maxlength: 80 });
    if (name?.trim()) editor.addScreen(name.trim());
  }
  async function removeScreen() {
    const { screen } = editor;
    if (!screen) return;
    if (await dialogs.confirm({ title: t("Usunąć ekran?"), text: t("Ekran „{0}” ma {1} elementów.", screen.name || screen.id, screen.items?.length ?? 0), confirmLabel: t("Usuń"), danger: true })) editor.removeScreen();
  }
  const middle = () => ({ x: Math.round((editor.screen?.width ?? 1600) / 20) * 10 - 40, y: Math.round((editor.screen?.height ?? 900) / 20) * 10 - 40 });
  const place = (s: HmiSymbol) => editor.add({ kind: "symbol", use: s.id, ...middle() }, s.id);
  /** A button on the drawing together with the set that it writes. */
  function setButton() {
    const to = sets.create(t("Ustaw zmienne"));
    if (!to) return;
    editor.add({ kind: "symbol", use: "button", w: 130, label: t("Ustaw zmienne"), action: { do: "apply", to }, ...middle() }, "ustaw");
    signs.openSet(to);
  }
  function newSymbol() {
    const id = freeId("symbol", editor.symbols.keys());
    fresh = { id, name: t("Nowy symbol"), w: 80, h: 60, svg: '<svg viewBox="0 0 80 60"><rect id="body" x="2" y="2" width="76" height="56" rx="4" fill="#c3cbd1" stroke="#4b5760"/></svg>', params: ["on"], rules: [{ layer: "body", when: "{on}", fill: "#22a45d" }] };
  }
  function start() {
    editor.addScreen("Linia");
    editor.editing = true;
  }
  async function apply() {
    const read = parseHmi(json ?? "");
    if ("error" in read) return void (wrong = read.error);
    const hmi = JSON.stringify(read.hmi);
    const refused = await unusable({ plant: "", hmi });
    if (refused) return void (wrong = refused);
    void scene.set({ plant: scene.texts.plant, hmi });
    [json, wrong] = [null, ""];
  }
  function key(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey) || !editing || e.defaultPrevented) return;
    // A field has a history of its own.
    if ((e.target as Element).matches("input, textarea, select")) return;
    const k = e.key.toLowerCase();
    if (k === "z" && !e.shiftKey) void scene.undo();
    else if (k === "y" || (k === "z" && e.shiftKey)) void scene.redo();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  const bad = $derived(s7.on && editor.screen ? s7.problems.length : 0);
</script>

{#if shown}{#key shown.id}<SymbolDialog symbol={shown} onClose={() => ((open = null), (fresh = null))} />{/key}{/if}
<OfferBar />
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="page" onkeydown={key}>
  <div class="bar" role="toolbar" aria-label={t("Wizualizacja")}>
    <div class="mode">
      <button type="button" class="tia-btn" class:active={!editing} aria-pressed={!editing} onclick={() => (editor.editing = false)}><Icon name="play" size={12} /> {t("Podgląd")}</button>
      <button type="button" class="tia-btn" class:active={editing} aria-pressed={editing} disabled={!!editor.error} onclick={() => (editor.editing = true)}><Icon name="edit" size={12} /> {t("Edycja")}</button>
    </div>
    <div class="screens" role="tablist" aria-label={t("Ekrany")}>
      {#each editor.screens as s (s.id)}<button type="button" role="tab" aria-selected={editor.screen?.id === s.id} class:active={editor.screen?.id === s.id} onclick={() => editor.open(s.id)}>{s.name || s.id}</button>{/each}
      {#if editing}
        <button type="button" title={t("Dodaj ekran")} aria-label={t("Dodaj ekran")} disabled={editor.screens.length >= 20} onclick={() => void addScreen()}><Icon name="plus" size={12} /></button>
        {#if editor.screen}<button type="button" title={t("Usuń ten ekran")} aria-label={t("Usuń ten ekran")} onclick={() => void removeScreen()}><Icon name="trash" size={12} /></button>{/if}
      {/if}
    </div>
    <span class="gap"></span>
    {#if !editing && s7.on && s7.plan?.start?.length}<button type="button" class="tia-btn tia-btn-primary" disabled={s7.status?.state === "fault"} onclick={() => void s7.launch()}><Icon name="play" size={12} /> {t("Rozruch linii")}</button>{/if}
    <button type="button" class="tia-btn" title={t("Cofnij ({0})", withMod('Z'))} aria-label={t("Cofnij")} disabled={!scene.canUndo} onclick={() => void scene.undo()}><Icon name="undo" size={13} /></button>
    <button type="button" class="tia-btn" title={t("Ponów")} aria-label={t("Ponów")} disabled={!scene.canRedo} onclick={() => void scene.redo()}><Icon name="redo" size={13} /></button>
    <select aria-label={t("Powiększenie")} bind:value={editor.zoom}>
      <option value={0}>{t("Dopasuj")}</option>
      {#each ZOOMS as z (z)}<option value={z}>{z * 100}%</option>{/each}
      {#if editor.zoom && !ZOOMS.includes(editor.zoom)}<option value={editor.zoom}>{Math.round(editor.zoom * 100)}%</option>{/if}
    </select>
    <button type="button" class="tia-btn" title={t("Sygnały i wizualizacja jako plik")} onclick={() => void exportScene()}><Icon name="download" size={13} /> {t("Eksportuj…")}</button>
    <label class="tia-btn"><Icon name="folder-open" size={13} /> {t("Importuj…")}<input type="file" accept=".json" onchange={importScene} /></label>
    {#if editing}<button type="button" class="tia-btn" title={t("Cała wizualizacja jako tekst")} onclick={() => (json = json === null ? JSON.stringify(editor.hmi, null, 2) : null)}>{t("JSON")}</button>{/if}
  </div>
  {#if signs.all.length && !editor.error}<Layers />{/if}
  {#if signs.error}<p class="wrong" role="alert">{t("Nie wczytano listy sygnałów: {0}", signs.error)}</p>{/if}
  {#if s7.cut}<p class="wrong" role="alert">{t("Na ekranie jest za dużo zmiennych naraz: {0} z nich nie jest odświeżanych. Podziel je na więcej ekranów.", s7.cut)}</p>{/if}
  {#if !s7.on && editor.screen && !editing}<p class="hint">{t("Kliknij „Symuluj program” na pasku powyżej, aby obraz ożył.")}</p>{/if}
  {#if s7.status && s7.on && s7.status.state !== "run" && !editing}<p class="hint">{t("Sterownik nie pracuje. Kliknij „Uruchom” na pasku powyżej.")}</p>{/if}
  {#if editor.error}<p class="wrong" role="alert">{t("Wizualizacji w projekcie nie da się odczytać: {0} Popraw ją przez „Importuj…” albo „Cofnij”.", editor.error)}</p>{/if}

  {#if json !== null}
    <div class="json">
      <textarea aria-label={t("Wizualizacja jako JSON")} spellcheck="false" bind:value={json}></textarea>
      {#if wrong}<p class="wrong" role="alert">{wrong}</p>{/if}
      <div><button type="button" class="tia-btn tia-btn-primary" onclick={apply}>{t("Zastosuj")}</button> <button type="button" class="tia-btn" onclick={() => ([json, wrong] = [null, ""])}>{t("Anuluj")}</button></div>
    </div>
  {:else if editor.screen}
    <div class="work">
      {#if editing}
        <aside class="palette" aria-label={t("Elementy do wstawienia")}>
          {#if signs.missing.length}<Tray />{/if}
          <h4>{t("Wstaw")}</h4>
          <button type="button" onclick={() => editor.add({ kind: "text", text: t("Tekst"), size: 16, ...middle() }, "tekst")}><b>T</b> {t("Tekst")}</button>
          <button type="button" onclick={() => editor.add({ kind: "value", value: "", size: 16, ...middle() }, "wartosc")}><b>0,0</b> {t("Wartość zmiennej")}</button>
          <button type="button" onclick={() => editor.add({ kind: "track", track: s7.plan?.tracks?.[0]?.name ?? "", points: [[0, 0], [300, 0]], ...middle() }, "tor")}><b>━</b> {t("Tor z wózkami")}</button>
          <button type="button" title={t("Przycisk, który jednym kliknięciem wpisuje wiele wartości")} onclick={setButton}><Icon name="check" size={13} /> {t("Przycisk „Ustaw zmienne”")}</button>
          <h4>{t("Symbole")}</h4>
          <input type="search" placeholder={t("Szukaj symbolu…")} aria-label={t("Szukaj symbolu")} bind:value={search} />
          {#each groupedSymbols(editor.symbols.values(), search) as g (g.title)}
            <details open={!!search.trim() || ![ICONS(), SIGNS()].includes(g.title)}>
              <summary>{g.title} ({g.symbols.length})</summary>
              <div class="symbols">
                {#each g.symbols as s (s.id)}
                  <button type="button" title={t("{0}: kliknij, aby wstawić", s.name || s.id)} onclick={() => place(s)}>
                    <svg viewBox="0 0 {s.w} {s.h}"><Art svg={s.svg} w={s.w} h={s.h} looks={NONE} /></svg>
                    <span>{s.name || s.id}</span>
                  </button>
                {/each}
              </div>
            </details>
          {:else}<p class="nothing">{t("Nie ma takiego symbolu.")}</p>{/each}
          <button type="button" onclick={newSymbol}><Icon name="plus" size={12} /> {t("Nowy symbol albo plik SVG…")}</button>
        </aside>
      {/if}
      {#key editor.screen.id}<Canvas screen={editor.screen} />{/key}
      {#if signs.set}
        <aside class="set" aria-label={t("Zestaw zmiennych")}>
          <div class="title">
            <h3>{sets.one(signs.set)?.name || t("Zestaw zmiennych")}</h3>
            <button type="button" class="tia-btn" aria-label={t("Zamknij zestaw zmiennych")} title={t("Zamknij")} onclick={() => (signs.set = "")}>×</button>
          </div>
          {#key signs.set}<SetView id={signs.set} {editing} onvariable={(name) => signs.choose(name)} />{/key}
        </aside>
      {:else if editing}<Inspector onsymbol={(id) => (open = id)} />{:else if signs.panel}<SignalPanel />{/if}
    </div>
    {#if signs.all.length}<p class="model">{t("Model, nie dowód bezpieczeństwa. Oznaczenia safety pochodzą z importu i z nazw, a obwód bezpieczeństwa jest odtworzony w symulacji.")}</p>{/if}
    {#if bad}
      <button type="button" class="problems" onclick={() => mirror.open({ key: "plant", label: t("Instalacja") })}>{t("{0} wpisów w opisie instalacji nie pasuje do programu. Pokaż na stronie Instalacja", bad)}</button>
    {/if}
  {:else if !editor.error}
    <div class="empty">
      <h2>{t("Ten projekt nie ma jeszcze wizualizacji")}</h2>
      <p>{t("Może ją przygotować AI podłączone przez MCP z pełnym dostępem. Napisz mu na przykład:")}</p>
      <blockquote>{t("Przeanalizuj otwarty projekt S7, przygotuj sygnały startowe i prostą wizualizację całej linii, a potem sprawdź, czy linia rusza.")}</blockquote>
      <p>{t("Wszystko, co przygotuje, zmienisz później tutaj. Możesz też zacząć od pustego ekranu albo wczytać plik od kolegi.")}</p>
      <div>
        <button type="button" class="tia-btn tia-btn-primary" onclick={start}><Icon name="plus" size={13} /> {t("Pusty ekran")}</button>
        {#if signs.used.length}<button type="button" class="tia-btn" disabled={signs.mapping} onclick={() => void signs.map()}>{signs.mapping ? t("Rozmieszczanie…") : t("Mapa wszystkich sygnałów ({0})", signs.used.length)}</button>{/if}
        <label class="tia-btn"><Icon name="folder-open" size={13} /> {t("Wczytaj plik…")}<input type="file" accept=".json" onchange={importScene} /></label>
      </div>
    </div>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    height: calc(100vh - 236px);
    min-height: 480px;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    padding: 6px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card);
    font-size: 12px;
  }
  .mode {
    display: flex;
    gap: 4px;
  }
  .screens {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    margin-left: 6px;
  }
  .screens button {
    padding: 5px 10px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    font-size: 12px;
    cursor: pointer;
  }
  .screens button.active {
    border-color: var(--accent);
    font-weight: 600;
  }
  .gap {
    flex: 1;
  }
  label input[type="file"] {
    display: none;
  }
  .hint {
    margin: 0;
    padding: 6px 16px;
    background: var(--bg-card-2);
    color: var(--text-muted);
    font-size: 12px;
  }
  .wrong {
    margin: 8px 16px;
    color: var(--red-text);
    font-size: 12.5px;
  }
  .work {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .model {
    margin: 0;
    padding: 4px 16px;
    border-top: 1px solid var(--border);
    background: var(--bg-card-2);
    color: var(--text-muted);
    font-size: 11.5px;
    font-weight: 600;
  }
  .set {
    flex: 0 0 380px;
    padding: 10px 12px 24px;
    overflow-y: auto;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: 12px;
  }
  .title {
    display: flex;
    gap: 8px;
    align-items: start;
    justify-content: space-between;
  }
  .title h3 {
    margin: 0 0 4px;
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }
  .palette {
    display: grid;
    flex: 0 0 200px;
    gap: 4px;
    align-content: start;
    padding: 10px;
    overflow-y: auto;
    border-right: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: 11.5px;
  }
  .palette h4 {
    margin: 4px 0 2px;
    font-size: 12px;
  }
  .palette button {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 5px 7px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    font-size: 11.5px;
    text-align: left;
    cursor: pointer;
  }
  .palette button:hover {
    border-color: var(--accent);
  }
  .palette b {
    min-width: 24px;
  }
  .palette input {
    width: 100%;
  }
  .palette summary {
    padding: 4px 0;
    color: var(--text-muted);
    font-weight: 600;
    cursor: pointer;
  }
  .nothing {
    margin: 4px 0;
    color: var(--text-muted);
  }
  .symbols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }
  .palette .symbols button {
    display: grid;
    gap: 3px;
    justify-items: center;
    padding: 6px 3px 4px;
    font-size: 10.5px;
    text-align: center;
  }
  .symbols svg {
    width: 56px;
    height: 30px;
  }
  .symbols span {
    overflow-wrap: anywhere;
  }
  .json {
    display: grid;
    flex: 1;
    grid-template-rows: 1fr auto auto;
    gap: 8px;
    padding: 10px 16px;
  }
  .json textarea {
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  .problems {
    border: 0;
    text-align: left;
    cursor: pointer;
    padding: 5px 16px;
    background: var(--amber-soft);
    color: var(--amber-text);
    font-size: 12px;
  }
  .empty {
    max-width: 640px;
    margin: 40px auto;
    padding: 0 16px;
    font-size: 13px;
    line-height: 1.55;
  }
  .empty h2 {
    font-size: 16px;
  }
  blockquote {
    margin: 10px 0;
    padding: 10px 14px;
    border-left: 3px solid var(--accent);
    background: var(--bg-card);
  }
</style>
