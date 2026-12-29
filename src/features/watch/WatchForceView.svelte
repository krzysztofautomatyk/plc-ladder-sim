<script lang="ts">
  /**
   * Top-level Watch / Force table view:
   * sections, 1–10 columns and draggable column widths. Bit inputs and
   * markers toggle with a click; holding/internal words open the force dialog.
   */
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { onlyAllowed } from "../../shared/lib/onlyAllowed";
  import { addressRule } from "../../shared/ladder/fieldTyping";
  import { ladder } from "../ladder/lib/ladderEditing.svelte";
  import {
    defaultWatchColors,
    fitColumnWidths,
    resizeWidths,
    resizedColumnWidths,
    WATCH_COLUMN_CHOICES,
  } from "../../shared/project/watchTables";
  import { trend } from "./trend.svelte";
  import TrendChart from "./TrendChart.svelte";
  import { itemParsed } from "./watchCell";
  import WatchCell from "./WatchCell.svelte";
  import WatchPalette from "./WatchPalette.svelte";
  import WatchSectionHead from "./WatchSectionHead.svelte";

  let addDrafts = $state<Record<string, string>>({});
  let sectionMenu = $state<string | null>(null);
  let scrollEl = $state<HTMLDivElement | null>(null);
  /** Width available to the table inside .wf-scroll (after its padding). */
  let availableWidth = $state(0);

  $effect(() => {
    const el = scrollEl;
    if (!el) return;
    const measure = () => {
      const style = getComputedStyle(el);
      const left = parseFloat(style.paddingLeft) || 0;
      const right = parseFloat(style.paddingRight) || 0;
      availableWidth = Math.max(0, Math.floor(el.clientWidth - left - right));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  });

  /** An address inside the allocation, or the name of a tag. */
  const addRule = $derived({
    ...addressRule("any", plc.symbols, plc.memoryConfig),
    refused: (text: string) => (plc.message = t("Nie ma takiego tagu ani adresu: {0}", text)),
  });

  const table = $derived(
    plc.watchTables.find((table) => table.id === plc.selectedWatchTableId) ?? plc.watchTables[0] ?? null,
  );
  const colors = $derived(
    table ? (table.colors?.length ? table.colors : defaultWatchColors()) : [],
  );
  const preferredWidths = $derived(table ? resizeWidths(table.columnWidths, table.columns) : []);
  /** Table border is 1px on each side; columns share the inner content width. */
  const fittedContentWidth = $derived(availableWidth > 0 ? Math.max(0, availableWidth - 2) : 0);
  const widths = $derived(
    table
      ? fittedContentWidth > 0
        ? fitColumnWidths(preferredWidths, fittedContentWidth)
        : preferredWidths
      : [],
  );
  const gridStyle = $derived(`grid-template-columns: ${widths.map((w) => `${w}px`).join(" ")}`);
  const columnsWidth = $derived(widths.reduce((sum, w) => sum + w, 0));
  const tableWidth = $derived(
    fittedContentWidth > 0
      ? Math.max(availableWidth, columnsWidth + 2)
      : columnsWidth,
  );

  /** Addresses of the table, for the time chart. */
  const watched = $derived([
    ...new Set(
      (table?.sections ?? []).flatMap((s) => s.items.flatMap((i) => itemParsed(i)?.display ?? [])),
    ),
  ]);

  function addItem(tableId: string, sectionId: string) {
    const raw = addDrafts[sectionId] ?? "";
    if (plc.addWatchItem(tableId, sectionId, raw)) {
      addDrafts = { ...addDrafts, [sectionId]: "" };
    }
  }

  function startResize(e: PointerEvent, tableId: string, index: number) {
    if (!table) return;
    e.preventDefault();
    const startX = e.clientX;
    const startPreferred = [...preferredWidths];
    const startAvailable = fittedContentWidth;
    const move = (ev: PointerEvent) => {
      const next = resizedColumnWidths(
        startPreferred,
        startAvailable,
        index,
        ev.clientX - startX,
      );
      const width = next[index];
      if (width != null) plc.setWatchColumnWidth(tableId, index, width);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }
</script>

<svelte:window
  onclick={(e) => {
    if (!(e.target as HTMLElement | null)?.closest(".wf-sec-more")) sectionMenu = null;
  }}
/>

<div
  class="wf-view"
  class:work-mode={plc.watchMode === "work"}
  class:wf-drop={ladder.overWatch === ""}
  data-watch-section=""
>
  <div class="wf-mode-bar">
    <span class="wf-mode-title">
      {t("Watch / Force")}
      <small>· {plc.watchMode === "edit" ? t("tryb edycji") : t("tryb pracy")}</small>
    </span>
    <div class="wf-mode-switch" role="group" aria-label={t("Tryb widoku Watch / Force")}>
      <button
        type="button"
        class:active={plc.watchMode === "edit"}
        title={t("Pełna edycja: zmiana nazw, kolumn, kolorów, dostępów, kolejności i sekcji")}
        onclick={() => plc.setWatchMode("edit")}>{t("✎ Edycja")}</button
      >
      <button
        type="button"
        class:active={plc.watchMode === "work"}
        title={t("Tryb pracy: tylko wartości, sterowanie i kolory — bez zbędnych kontrolek")}
        onclick={() => plc.setWatchMode("work")}>{t("▶ Praca")}</button
      >
    </div>
    <button
      type="button"
      class="tia-btn"
      class:tia-btn-primary={trend.open}
      aria-pressed={trend.open}
      title={t("Przebieg sygnałów w czasie, zapisywany w każdym skanie")}
      onclick={() => trend.toggle(watched)}>{t("Wykres")}</button
    >
    {#if plc.watchMode === "edit"}
      <button type="button" class="tia-btn" onclick={() => plc.addWatchTable()}
        >{t("+ Nowa tabela")}</button
      >
    {/if}
  </div>

  {#if plc.watchMode === "edit"}
    <div class="tia-page-header">
      <div>
        <h1>{t("Watch / Force tables")}</h1>
        <p>
          {t("Tryb edycji: sekcje, 1–10 kolumn, zmieniana szerokość kolumn, paleta kolorów, dostęp RO/RW, tryb zapisu bitów i kolejność. W trybie pracy wszystkie zbędne kontrolki znikają.")}
        </p>
      </div>
    </div>
  {/if}

  <div class="wf-tabs">
    {#each plc.watchTables as one (one.id)}
      <button
        type="button"
        class="wf-tab"
        class:active={table?.id === one.id}
        onclick={() => plc.openWatchTable(one.id)}>{one.name || t("(bez nazwy)")}</button
      >
    {/each}
  </div>

  {#if trend.open}
    <TrendChart {watched} />
  {/if}

  {#if table}
    {#if plc.watchMode === "edit"}
      <div class="wf-toolbar">
      <label class="wf-name">
        {t("Nazwa tabeli")}
        <input
          value={table.name}
          oninput={(e) => plc.renameWatchTable(table.id, e.currentTarget.value)}
        />
      </label>
      <div class="wf-cols">
        <span>{t("Kolumny:")}</span>
        {#each WATCH_COLUMN_CHOICES as n (n)}
          <button
            type="button"
            class="wf-col-btn"
            class:active={table.columns === n}
            onclick={() => plc.setWatchColumns(table.id, n)}>{n}</button
          >
        {/each}
      </div>
      <button type="button" class="tia-btn" onclick={() => plc.addWatchSection(table.id)}
        >{t("+ Sekcja")}</button
      >
      <button
        type="button"
        class="tia-btn"
        title={t("Dodaj wszystkie tagi z PLC tags, których nie ma jeszcze w tej tabeli")}
        onclick={() => plc.addAllSymbolsToWatchTable(table.id)}>{t("+ Dodaj wszystkie tagi")}</button
      >
      <button
        type="button"
        class="tia-btn"
        onclick={() => plc.removeWatchTable(table.id)}>{t("Usuń tabelę")}</button
      >
      <span class="wf-width-info">{t("szerokość: {0} px", tableWidth)}</span>
      </div>
    {/if}

    {#if plc.watchMode === "edit"}
      <WatchPalette {table} {colors} />
    {/if}

    <datalist id="wf-symbol-list">
      {#each plc.symbols as s (s.id)}
        <option value={s.name}>{s.address_display} · {s.comment}</option>
      {/each}
    </datalist>

    <div class="wf-scroll" bind:this={scrollEl}>
      <div class="wf-table" style="width:{tableWidth}px">
        {#if plc.watchMode === "edit"}
          <div class="wf-col-head" style={gridStyle}>
            {#each widths as w, i (i)}
              <div class="wf-col-title" style="width:{w}px">
                <span>{t("Kolumna {0}", i + 1)}</span>
                <span class="wf-w">{t("{0}px", w)}</span>
                <span
                  class="wf-resizer"
                  role="separator"
                  aria-orientation="vertical"
                  aria-label={t("Zmień szerokość kolumny {0}", i + 1)}
                  title={t("Przeciągnij, aby zmienić szerokość kolumny")}
                  onpointerdown={(e) => startResize(e, table.id, i)}
                ></span>
              </div>
            {/each}
          </div>
        {/if}

        {#each table.sections as section, si (section.id)}
          <section
            class="wf-section"
            class:wf-drop={ladder.overWatch === section.id}
            data-watch-section={section.id}
          >
            <WatchSectionHead
              {table}
              {section}
              index={si}
              menuOpen={sectionMenu === section.id}
              onmenu={(open) => (sectionMenu = open ? section.id : null)}
            />
            {#if section.collapsed !== true}
            <div class="wf-grid" style={gridStyle}>
              {#each section.items as item, ii (item.id)}
                <WatchCell {table} {section} {item} index={ii} {colors} />
              {/each}
              {#if section.items.length === 0 && plc.watchMode === "edit"}
                <div class="wf-empty" style="grid-column:1 / -1">
                  {t("Brak zmiennych w tej sekcji. Wpisz tag lub adres poniżej albo przeciągnij element ze schematu.")}
                </div>
              {/if}
            </div>
            {/if}
            {#if plc.watchMode === "edit"}
              <div class="wf-add">
                <input
                  use:onlyAllowed={addRule}
                  list="wf-symbol-list"
                  placeholder={t("Tag lub adres (np. Start_PB, I0, Q4, R20, MR3)")}
                  value={addDrafts[section.id] ?? ""}
                  oninput={(e) => {
                    addDrafts = { ...addDrafts, [section.id]: e.currentTarget.value };
                  }}
                  onkeydown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      addItem(table.id, section.id);
                    }
                  }}
                />
                <button
                  type="button"
                  class="tia-btn"
                  onclick={() => addItem(table.id, section.id)}>{t("+ Dodaj zmienną")}</button
                >
              </div>
            {/if}
          </section>
        {/each}
      </div>
    </div>
  {:else}
    <p class="wf-empty-page">{t("Brak tabel Watch/Force. Kliknij „+ Nowa tabela”.")}</p>
  {/if}
</div>

<style>
  .wf-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--tia-paper);
  }
  .wf-drop {
    outline: 2px solid var(--green);
    outline-offset: -2px;
  }
  .wf-mode-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 4px 12px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--tia-border);
    flex-shrink: 0;
  }
  .wf-mode-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--tia-blue-dark);
  }
  .wf-mode-title small {
    font-weight: 400;
    color: var(--tia-muted);
  }
  .wf-mode-switch {
    display: inline-flex;
    flex-shrink: 0;
    white-space: nowrap;
    border: 1px solid var(--tia-border);
    border-radius: 3px;
    overflow: hidden;
    background: var(--bg-card);
  }
  .wf-mode-switch button {
    border: none;
    border-right: 1px solid var(--tia-border-light);
    background: transparent;
    padding: 3px 11px;
    font-size: 11px;
    font-weight: 600;
    color: var(--tia-muted);
  }
  .wf-mode-switch button:last-child {
    border-right: none;
  }
  .wf-mode-switch button.active {
    background: var(--tia-blue);
    color: var(--accent-contrast);
  }
  .wf-view.work-mode .wf-scroll {
    padding: 6px 8px 16px;
  }
  .wf-view.work-mode .wf-table {
    box-shadow: none;
  }
  .wf-view.work-mode .wf-tabs {
    padding-top: 3px;
  }
  .wf-view.work-mode .wf-tab {
    padding: 3px 10px;
  }
  .wf-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 6px 12px 0;
    border-bottom: 1px solid var(--tia-border);
    background: var(--tia-toolbar);
    flex-shrink: 0;
  }
  .wf-tab {
    border: 1px solid var(--tia-border);
    border-bottom: none;
    background: var(--bg-card-2);
    color: var(--tia-muted);
    border-radius: 3px 3px 0 0;
    padding: 5px 12px;
    font-size: 12px;
  }
  .wf-tab.active {
    background: var(--bg-card);
    color: var(--tia-blue-dark);
    font-weight: 700;
    border-bottom: 1px solid var(--bg-card);
    margin-bottom: -1px;
  }
  .wf-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    flex-shrink: 0;
    font-size: 12px;
  }
  .wf-name {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    color: var(--tia-blue-dark);
  }
  .wf-name input {
    width: 220px;
    font-weight: 700;
  }
  .wf-cols {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--tia-muted);
  }
  .wf-col-btn {
    min-width: 28px;
    padding: 3px 6px;
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
    border-radius: 2px;
    font-size: 12px;
    font-weight: 600;
  }
  .wf-col-btn.active {
    background: var(--tia-blue);
    border-color: var(--tia-blue-dark);
    color: var(--accent-contrast);
  }
  .wf-width-info {
    margin-left: auto;
    font-family: var(--font-mono);
    color: var(--tia-muted);
    font-size: 11px;
  }
  .wf-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 10px 12px 24px;
    background: var(--bg-editor);
  }
  .wf-table {
    background: var(--bg-card);
    border: 1px solid var(--tia-border);
    box-shadow: 0 1px 3px var(--shadow-sm);
  }
  .wf-col-head {
    display: grid;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--tia-border);
    user-select: none;
  }
  .wf-col-title {
    position: relative;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 4px;
    padding: 5px 8px;
    font-size: 11px;
    font-weight: 700;
    color: var(--tia-blue-dark);
    border-right: 1px solid var(--tia-border-light);
    min-width: 0;
    box-sizing: border-box;
  }
  .wf-col-title > span:first-child {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-col-title:last-child {
    border-right: none;
  }
  .wf-w {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-mono);
    font-weight: 400;
    color: var(--tia-muted);
    font-size: 10px;
  }
  .wf-resizer {
    position: absolute;
    right: -4px;
    top: 0;
    width: 8px;
    height: 100%;
    cursor: col-resize;
    z-index: 3;
    touch-action: none;
  }
  .wf-resizer:hover {
    background: color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .wf-section {
    border-bottom: 1px solid var(--tia-border);
  }
  .wf-section:last-child {
    border-bottom: none;
  }
  .wf-grid {
    display: grid;
    align-items: stretch;
  }
  .wf-empty {
    padding: 10px;
    font-size: 11px;
    color: var(--tia-muted);
    background: var(--bg-card);
    border-right: 1px solid var(--tia-border-light);
  }
  .wf-empty-page {
    padding: 24px;
    color: var(--tia-muted);
  }
  .wf-add {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px 8px;
    background: var(--bg-card);
  }
  .wf-add input {
    flex: 1 1 140px;
    min-width: 0;
    max-width: 360px;
    font-family: var(--font-mono);
    font-size: 11px;
  }
</style>
