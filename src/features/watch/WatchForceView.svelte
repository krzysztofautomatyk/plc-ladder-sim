<script lang="ts">
  /**
   * Top-level Watch / Force table view:
   * sections, 1–10 columns and draggable column widths. Bit inputs and
   * markers toggle with a click; holding/internal words open the force dialog.
   */
  import { plc } from "../../shared/stores/plc.svelte";
  import { formatAddress, parseVarString, type ParsedVar } from "../ladder/lib/addressFormat";
  import {
    defaultWatchColors,
    fitColumnWidths,
    resizeWidths,
    resizedColumnWidths,
    WATCH_COLUMN_CHOICES,
  } from "../../shared/lib/watchTables";
  import type {
    WatchAccess,
    WatchColor,
    WatchColorCondition,
    WatchItem,
    WatchWriteMode,
  } from "../../shared/lib/types";

  type ForceState = {
    address: string;
    label: string;
    desc: string;
    area: "holding" | "memory_word";
    index: number;
    draft: string;
    error: string;
  };

  let addDrafts = $state<Record<string, string>>({});
  let sectionMenu = $state<string | null>(null);
  let forceDlg = $state<ForceState | null>(null);
  let forceInputEl = $state<HTMLInputElement | null>(null);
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

  $effect(() => {
    if (forceDlg && forceInputEl) {
      queueMicrotask(() => {
        forceInputEl?.focus();
        forceInputEl?.select();
      });
    }
  });

  const table = $derived(
    plc.watchTables.find((t) => t.id === plc.selectedWatchTableId) ?? plc.watchTables[0] ?? null,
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

  function symFor(parsed: ParsedVar) {
    return plc.symbols.find(
      (s) => s.area === parsed.address.area && s.index === parsed.address.index,
    );
  }

  function nameFor(parsed: ParsedVar): string {
    return (symFor(parsed)?.name ?? parsed.display).trim() || parsed.display;
  }

  function descFor(parsed: ParsedVar): string {
    return (symFor(parsed)?.comment ?? "").trim();
  }

  function itemParsed(item: WatchItem): ParsedVar | null {
    if (item.tagId) {
      const sym = plc.symbols.find((s) => s.id === item.tagId);
      if (sym) {
        const bit = parseVarString(item.address)?.bit ?? null;
        const resolved = parseVarString(
          formatAddress({ area: sym.area, index: sym.index, bit }),
        );
        if (resolved) return resolved;
      }
    }
    return parseVarString(item.address);
  }

  function isWord(parsed: ParsedVar): boolean {
    if (parsed.bit != null) return false;
    const area = parsed.address.area;
    return area === "holding" || area === "memory_word" || area === "input_reg";
  }

  function valueOf(parsed: ParsedVar): boolean | number {
    const m = plc.memory;
    const a = parsed.address;
    const bit = a.bit ?? null;
    switch (a.area) {
      case "discrete":
        return Boolean(m.discrete_inputs?.[a.index]);
      case "coil":
        return Boolean(m.coils?.[a.index]);
      case "memory_bit":
        return Boolean(m.memory_bits?.[a.index]);
      case "holding": {
        const w = m.holding_registers?.[a.index] ?? 0;
        return bit == null ? w : Boolean((w >> bit) & 1);
      }
      case "memory_word": {
        const w = m.memory_words?.[a.index] ?? 0;
        return bit == null ? w : Boolean((w >> bit) & 1);
      }
      case "input_reg": {
        const w = m.input_registers?.[a.index] ?? 0;
        return bit == null ? w : Boolean((w >> bit) & 1);
      }
    }
  }

  function canToggleInput(parsed: ParsedVar): boolean {
    const area = parsed.address.area;
    return parsed.bit == null && (area === "discrete" || area === "memory_bit");
  }

  function canToggleCoil(parsed: ParsedVar): boolean {
    return (
      parsed.bit == null &&
      parsed.address.area === "coil" &&
      plc.status?.run_state !== "run"
    );
  }

  function canForce(parsed: ParsedVar): boolean {
    if (parsed.bit != null) return false;
    const a = parsed.address;
    if (a.area === "memory_word") return true;
    // Holding registers R2048+ / R3072+ are timer/counter banks — read only here.
    return a.area === "holding" && a.index < 2048;
  }

  function accessOf(item: WatchItem): WatchAccess {
    return item.access === "ro" ? "ro" : "rw";
  }

  function colorOf(item: WatchItem): WatchColor | null {
    if (!item.colorId) return null;
    return colors.find((c) => c.id === item.colorId) ?? null;
  }

  function isColorActive(item: WatchItem, value: boolean | number): boolean {
    const when: WatchColorCondition = item.colorWhen ?? "on";
    if (when === "always") return true;
    if (when === "off") return !Boolean(value);
    return Boolean(value);
  }

  function writeHint(mode: WatchWriteMode): string {
    if (mode === "hold1") return "przytrzymaj = 1, puść = 0";
    if (mode === "hold0") return "przytrzymaj = 0, puść = 1";
    return "klik = przełącz 0/1";
  }

  function isCellColored(item: WatchItem, parsed: ParsedVar | null): boolean {
    if (!parsed) return false;
    const color = colorOf(item);
    return !!color && isColorActive(item, valueOf(parsed));
  }

  function cellStyleFor(item: WatchItem, parsed: ParsedVar | null): string {
    if (!parsed) return "";
    const color = colorOf(item);
    if (!color || !isColorActive(item, valueOf(parsed))) return "";
    return `background:${color.background};color:${color.foreground}`;
  }

  function setAccess(item: WatchItem, sectionId: string, value: string) {
    if (!table) return;
    plc.setWatchItemAccess(table.id, sectionId, item.id, value === "ro" ? "ro" : "rw");
  }

  function setColor(item: WatchItem, sectionId: string, value: string) {
    if (!table) return;
    plc.setWatchItemColor(table.id, sectionId, item.id, value || null);
  }

  function setColorWhen(item: WatchItem, sectionId: string, value: string) {
    if (!table) return;
    const when: WatchColorCondition = value === "always" || value === "off" ? value : "on";
    plc.setWatchItemColorWhen(table.id, sectionId, item.id, when);
  }

  function writeModeOf(item: WatchItem): WatchWriteMode {
    return item.writeMode === "hold1" || item.writeMode === "hold0" ? item.writeMode : "toggle";
  }

  function setWriteMode(item: WatchItem, sectionId: string, value: string) {
    if (!table) return;
    const mode: WatchWriteMode = value === "hold1" || value === "hold0" ? value : "toggle";
    plc.setWatchItemWriteMode(table.id, sectionId, item.id, mode);
  }

  async function writeBit(parsed: ParsedVar, value: boolean) {
    const area = parsed.address.area;
    if (area === "discrete") await plc.setDiscreteValue(parsed.address.index, value);
    else if (area === "memory_bit") await plc.setMemoryBitValue(parsed.address.index, value);
    else if (area === "coil") await plc.setCoilValue(parsed.address.index, value);
  }

  async function holdBit(parsed: ParsedVar, mode: WatchWriteMode, pressed: boolean) {
    if (mode === "toggle") return;
    await writeBit(parsed, mode === "hold1" ? pressed : !pressed);
  }

  async function toggleItem(parsed: ParsedVar) {
    const area = parsed.address.area;
    if (area === "discrete") await plc.toggleDiscrete(parsed.address.index);
    else if (area === "memory_bit") await plc.toggleMemoryBit(parsed.address.index);
    else if (area === "coil") await plc.toggleCoil(parsed.address.index);
  }

  function openForce(parsed: ParsedVar) {
    const a = parsed.address;
    if (a.area !== "holding" && a.area !== "memory_word") return;
    const val = valueOf(parsed);
    forceDlg = {
      address: parsed.display,
      label: nameFor(parsed),
      desc: descFor(parsed),
      area: a.area,
      index: a.index,
      draft: String(typeof val === "number" ? val : 0),
      error: "",
    };
  }

  async function applyForce() {
    if (!forceDlg) return;
    const raw = forceDlg.draft.trim();
    const value = Number(raw);
    if (!Number.isFinite(value) || value < 0 || value > 65535 || !Number.isInteger(value)) {
      forceDlg = { ...forceDlg, error: "Podaj liczbę całkowitą 0…65535" };
      return;
    }
    if (forceDlg.area === "memory_word") await plc.setMemoryWord(forceDlg.index, value);
    else await plc.setHolding(forceDlg.index, value);
    plc.message = `Wymuszono ${forceDlg.address} = ${value}`;
    forceDlg = null;
  }

  function onForceKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void applyForce();
    } else if (e.key === "Escape") {
      e.preventDefault();
      forceDlg = null;
    }
  }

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

<div class="wf-view" class:work-mode={plc.watchMode === "work"}>
  <div class="wf-mode-bar">
    <span class="wf-mode-title">
      Watch / Force
      <small>· {plc.watchMode === "edit" ? "tryb edycji" : "tryb pracy"}</small>
    </span>
    <div class="wf-mode-switch" role="group" aria-label="Tryb widoku Watch / Force">
      <button
        type="button"
        class:active={plc.watchMode === "edit"}
        title="Pełna edycja: zmiana nazw, kolumn, kolorów, dostępów, kolejności i sekcji"
        onclick={() => plc.setWatchMode("edit")}>✎ Edycja</button
      >
      <button
        type="button"
        class:active={plc.watchMode === "work"}
        title="Tryb pracy: tylko wartości, sterowanie i kolory — bez zbędnych kontrolek"
        onclick={() => plc.setWatchMode("work")}>▶ Praca</button
      >
    </div>
    {#if plc.watchMode === "edit"}
      <button type="button" class="tia-btn" onclick={() => plc.addWatchTable()}
        >+ Nowa tabela</button
      >
    {/if}
  </div>

  {#if plc.watchMode === "edit"}
    <div class="tia-page-header">
      <div>
        <h1>Watch / Force tables</h1>
        <p>
          Tryb edycji: sekcje, 1–10 kolumn, zmieniana szerokość kolumn, paleta kolorów,
          dostęp RO/RW, tryb zapisu bitów i kolejność. W trybie pracy wszystkie zbędne kontrolki
          znikają.
        </p>
      </div>
    </div>
  {/if}

  <div class="wf-tabs">
    {#each plc.watchTables as t (t.id)}
      <button
        type="button"
        class="wf-tab"
        class:active={table?.id === t.id}
        onclick={() => plc.openWatchTable(t.id)}>{t.name || "(bez nazwy)"}</button
      >
    {/each}
  </div>

  {#if table}
    {#if plc.watchMode === "edit"}
      <div class="wf-toolbar">
      <label class="wf-name">
        Nazwa tabeli
        <input
          value={table.name}
          oninput={(e) => plc.renameWatchTable(table.id, e.currentTarget.value)}
        />
      </label>
      <div class="wf-cols">
        <span>Kolumny:</span>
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
        >+ Sekcja</button
      >
      <button
        type="button"
        class="tia-btn"
        title="Dodaj wszystkie tagi z PLC tags, których nie ma jeszcze w tej tabeli"
        onclick={() => plc.addAllSymbolsToWatchTable(table.id)}>+ Dodaj wszystkie tagi</button
      >
      <button
        type="button"
        class="tia-btn"
        onclick={() => plc.removeWatchTable(table.id)}>Usuń tabelę</button
      >
      <span class="wf-width-info">szerokość: {tableWidth} px</span>
      </div>
    {/if}

    {#if plc.watchMode === "edit"}
      <details class="wf-palette">
      <summary>
        🎨 Kolory tabeli ({colors.length}) — osobna paleta tej tabeli (tło + kolor czcionki)
      </summary>
      <div class="wf-palette-grid">
        {#each colors as color (color.id)}
          <div
            class="wf-color-card"
            style="background:{color.background};color:{color.foreground}"
          >
            <div class="wf-color-top">
              <input
                class="wf-color-name"
                value={color.name}
                title="Nazwa koloru"
                aria-label="Nazwa koloru"
                oninput={(e) =>
                  plc.setWatchColor(table.id, color.id, { name: e.currentTarget.value })}
              />
              {#if colors.length > 1}
                <button
                  type="button"
                  class="wf-color-del"
                  title="Usuń kolor z palety"
                  onclick={() => plc.removeWatchColor(table.id, color.id)}>×</button
                >
              {/if}
            </div>
            <span class="wf-color-sample">Awaria 1</span>
            <div class="wf-color-pickers">
              <label title="Kolor tła">
                <span>Tło</span>
                <input
                  type="color"
                  value={color.background}
                  aria-label={`Tło: ${color.name}`}
                  oninput={(e) =>
                    plc.setWatchColor(table.id, color.id, { background: e.currentTarget.value })}
                />
              </label>
              <label title="Kolor czcionki">
                <span>Tekst</span>
                <input
                  type="color"
                  value={color.foreground}
                  aria-label={`Kolor czcionki: ${color.name}`}
                  oninput={(e) =>
                    plc.setWatchColor(table.id, color.id, { foreground: e.currentTarget.value })}
                />
              </label>
            </div>
          </div>
        {/each}
        <button
          type="button"
          class="tia-btn wf-color-add"
          onclick={() => plc.addWatchColor(table.id)}>+ Dodaj kolor</button
        >
      </div>
      </details>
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
                <span>Kolumna {i + 1}</span>
                <span class="wf-w">{w}px</span>
                <span
                  class="wf-resizer"
                  role="separator"
                  aria-orientation="vertical"
                  aria-label={`Zmień szerokość kolumny ${i + 1}`}
                  title="Przeciągnij, aby zmienić szerokość kolumny"
                  onpointerdown={(e) => startResize(e, table.id, i)}
                ></span>
              </div>
            {/each}
          </div>
        {/if}

        {#each table.sections as section, si (section.id)}
          <section class="wf-section">
            <div class="wf-sec-head" class:sec-hidden={section.collapsed === true}>
              {#if plc.watchMode === "edit"}
                <span class="wf-order">
                  <button
                    type="button"
                    class="wf-ord"
                    title="Przesuń sekcję wcześniej"
                    aria-label="Przesuń sekcję wcześniej"
                    disabled={si === 0}
                    onclick={() => plc.moveWatchSection(table.id, section.id, -1)}>↑</button
                  >
                  <button
                    type="button"
                    class="wf-ord"
                    title="Przesuń sekcję później"
                    aria-label="Przesuń sekcję później"
                    disabled={si === table.sections.length - 1}
                    onclick={() => plc.moveWatchSection(table.id, section.id, 1)}>↓</button
                  >
                </span>
                <input
                  class="wf-sec-name"
                  value={section.name}
                  oninput={(e) =>
                    plc.renameWatchSection(table.id, section.id, e.currentTarget.value)}
                  title="Nazwa sekcji"
                />
              {:else}
                <span class="wf-sec-title">{section.name}</span>
              {/if}
              {#if plc.watchMode === "edit"}
                <span class="wf-sec-count">{section.items.length} zm.</span>
              {/if}
              <button
                type="button"
                class="wf-mini wf-collapse-btn"
                aria-expanded={section.collapsed !== true}
                title={section.collapsed ? "Pokaż zawartość sekcji" : "Ukryj zawartość sekcji"}
                onclick={() => plc.toggleWatchSectionCollapsed(table.id, section.id)}
                >{section.collapsed ? "Pokaż" : "Ukryj"}</button
              >
              {#if plc.watchMode === "edit"}
                <button
                  type="button"
                  class="wf-mini wf-sec-del"
                  onclick={() => plc.removeWatchSection(table.id, section.id)}>Usuń sekcję</button
                >
              {/if}
              <div class="wf-sec-more">
                <button
                  type="button"
                  class="wf-mini wf-more-btn"
                  aria-haspopup="menu"
                  aria-expanded={sectionMenu === section.id}
                  aria-label={`Opcje sekcji ${section.name}: Pokaż / Ukryj`}
                  title="Opcje sekcji: Pokaż / Ukryj"
                  onclick={(e) => {
                    e.stopPropagation();
                    sectionMenu = sectionMenu === section.id ? null : section.id;
                  }}>⋯</button
                >
                {#if sectionMenu === section.id}
                  <div class="wf-sec-menu" role="menu" aria-label={`Opcje sekcji ${section.name}`}>
                    <button
                      type="button"
                      role="menuitem"
                      onclick={() => {
                        plc.toggleWatchSectionCollapsed(table.id, section.id);
                        sectionMenu = null;
                      }}
                      >{section.collapsed ? "Pokaż" : "Ukryj"}</button
                    >
                    {#if plc.watchMode === "edit"}
                      <div class="wf-sec-menu-sep"></div>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={si === 0}
                        onclick={() => {
                          plc.moveWatchSection(table.id, section.id, -1);
                          sectionMenu = null;
                        }}>Przenieś wcześniej</button
                      >
                      <button
                        type="button"
                        role="menuitem"
                        disabled={si === table.sections.length - 1}
                        onclick={() => {
                          plc.moveWatchSection(table.id, section.id, 1);
                          sectionMenu = null;
                        }}>Przenieś później</button
                      >
                      <div class="wf-sec-menu-sep"></div>
                      <button
                        type="button"
                        role="menuitem"
                        onclick={() => {
                          plc.removeWatchSection(table.id, section.id);
                          sectionMenu = null;
                        }}>Usuń sekcję</button
                      >
                    {/if}
                  </div>
                {/if}
              </div>
            </div>
            {#if section.collapsed !== true}
            <div class="wf-grid" style={gridStyle}>
              {#each section.items as item, ii (item.id)}
                {@const parsed = itemParsed(item)}
                {@const access = accessOf(item)}
                {@const mode = writeModeOf(item)}
                <div
                  class="wf-cell"
                  class:invalid={!parsed}
                  class:colored={isCellColored(item, parsed)}
                  class:readonly={access === "ro"}
                  style={cellStyleFor(item, parsed)}
                  title={parsed ? descFor(parsed) : ""}
                  data-access={access}
                  aria-disabled={access === "ro" ? "true" : undefined}
                >
                  {#if parsed}
                    {@const val = valueOf(parsed)}
                    {@const word = isWord(parsed)}
                    <div class="wf-line1">
                      <span class="wf-addr">{parsed.display}</span>
                      <span class="wf-tag" title={nameFor(parsed)}>{nameFor(parsed)}</span>
                      <span class="wf-value">
                        {#if access === "ro"}
                          {#if word}
                            <strong class="wf-num">{String(val)}</strong>
                          {:else}
                            <span class="wf-bit ro" class:on={Boolean(val)}
                              >{val ? "1" : "0"}</span
                            >
                          {/if}
                        {:else if word}
                          <strong class="wf-num">{String(val)}</strong>
                          {#if canForce(parsed)}
                            <button
                              type="button"
                              class="wf-btn"
                              title="Wymuś wartość…"
                              onclick={() => openForce(parsed)}>Force…</button
                            >
                          {/if}
                        {:else if canToggleInput(parsed)}
                          <button
                            type="button"
                            class="wf-bit"
                            class:on={Boolean(val)}
                            aria-pressed={Boolean(val)}
                            title={writeHint(mode)}
                            onclick={() => {
                              if (mode === "toggle") void toggleItem(parsed);
                            }}
                            onpointerdown={(e) => {
                              if (mode !== "toggle") {
                                e.currentTarget.setPointerCapture(e.pointerId);
                                void holdBit(parsed, mode, true);
                              }
                            }}
                            onpointerup={() => {
                              if (mode !== "toggle") void holdBit(parsed, mode, false);
                            }}
                            onpointercancel={() => {
                              if (mode !== "toggle") void holdBit(parsed, mode, false);
                            }}
                            >{val ? "1" : "0"}</button
                          >
                          {#if mode !== "toggle"}
                            <span
                              class="wf-hand"
                              role="img"
                              aria-label="Przytrzymaj"
                              title={writeHint(mode)}>✋</span
                            >
                          {/if}
                        {:else if canToggleCoil(parsed)}
                          <button
                            type="button"
                            class="wf-bit"
                            class:on={Boolean(val)}
                            aria-pressed={Boolean(val)}
                            title={writeHint(mode)}
                            onclick={() => {
                              if (mode === "toggle") void toggleItem(parsed);
                            }}
                            onpointerdown={(e) => {
                              if (mode !== "toggle") {
                                e.currentTarget.setPointerCapture(e.pointerId);
                                void holdBit(parsed, mode, true);
                              }
                            }}
                            onpointerup={() => {
                              if (mode !== "toggle") void holdBit(parsed, mode, false);
                            }}
                            onpointercancel={() => {
                              if (mode !== "toggle") void holdBit(parsed, mode, false);
                            }}
                            >{val ? "1" : "0"}</button
                          >
                          {#if mode !== "toggle"}
                            <span
                              class="wf-hand"
                              role="img"
                              aria-label="Przytrzymaj"
                              title={writeHint(mode)}>✋</span
                            >
                          {/if}
                        {:else}
                          <span class="wf-bit ro" class:on={Boolean(val)}
                            >{val ? "1" : "0"}</span
                          >
                        {/if}
                      </span>
                      {#if plc.watchMode === "edit"}
                        <span class="wf-order wf-item-order">
                          <button
                            type="button"
                            class="wf-ord"
                            title="Przesuń wcześniej"
                            aria-label="Przesuń wcześniej"
                            disabled={ii === 0}
                            onclick={() => plc.moveWatchItem(table.id, section.id, item.id, -1)}
                            >↑</button
                          >
                          <button
                            type="button"
                            class="wf-ord"
                            title="Przesuń później"
                            aria-label="Przesuń później"
                            disabled={ii === section.items.length - 1}
                            onclick={() => plc.moveWatchItem(table.id, section.id, item.id, 1)}
                            >↓</button
                          >
                        </span>
                        <button
                          type="button"
                          class="wf-del"
                          title="Usuń z tabeli"
                          onclick={() => plc.removeWatchItem(table.id, section.id, item.id)}
                          >×</button
                        >
                      {/if}
                    </div>
                    <div class="wf-desc" title={descFor(parsed)}>{descFor(parsed) || "—"}</div>
                    {#if plc.watchMode === "edit"}
                      <div class="wf-config">
                        <label title="Dostęp w tej tabeli: Read only albo Read/write">
                          <span class="wf-cfg-label">Dostęp</span>
                          <select
                            aria-label="Dostęp"
                            value={access}
                            onchange={(e) => setAccess(item, section.id, e.currentTarget.value)}
                          >
                            <option value="ro">Read only</option>
                            <option value="rw">Read/write</option>
                          </select>
                        </label>
                        {#if !word && access === "rw"}
                          <label title="Bit: przełączanie kliknięciem albo przytrzymanie = 1 / 0">
                            <span class="wf-cfg-label">Zapis</span>
                            <select
                              aria-label="Tryb zapisu bitu"
                              value={mode}
                              onchange={(e) => setWriteMode(item, section.id, e.currentTarget.value)}
                            >
                              <option value="toggle">Przełącz 0/1</option>
                              <option value="hold1">Przytrzymaj = 1</option>
                              <option value="hold0">Przytrzymaj = 0</option>
                            </select>
                          </label>
                        {/if}
                        <label title="Kolor komórki z palety tej tabeli">
                          <span class="wf-cfg-label">Kolor</span>
                          <select
                            aria-label="Kolor"
                            value={item.colorId ?? ""}
                            onchange={(e) => setColor(item, section.id, e.currentTarget.value)}
                          >
                            <option value="">— brak —</option>
                            {#each colors as c (c.id)}
                              <option value={c.id}>{c.name}</option>
                            {/each}
                          </select>
                        </label>
                        {#if item.colorId}
                          <label title="Kiedy kolor ma być widoczny">
                            <span class="wf-cfg-label">Kiedy</span>
                            <select
                              aria-label="Kiedy kolor"
                              value={item.colorWhen ?? "on"}
                              onchange={(e) =>
                                setColorWhen(item, section.id, e.currentTarget.value)}
                            >
                              <option value="on">gdy 1 / ≠0</option>
                              <option value="off">gdy 0</option>
                              <option value="always">zawsze</option>
                            </select>
                          </label>
                        {/if}
                      </div>
                    {/if}
                  {:else}
                    <div class="wf-line1">
                      <div class="wf-invalid">Nieprawidłowy adres: {item.address}</div>
                      {#if plc.watchMode === "edit"}
                        <button
                          type="button"
                          class="wf-del"
                          onclick={() => plc.removeWatchItem(table.id, section.id, item.id)}
                          >×</button
                        >
                      {/if}
                    </div>
                  {/if}
                </div>
              {/each}
              {#if section.items.length === 0 && plc.watchMode === "edit"}
                <div class="wf-empty" style="grid-column:1 / -1">
                  Brak zmiennych w tej sekcji — wpisz tag lub adres poniżej.
                </div>
              {/if}
            </div>
            {/if}
            {#if plc.watchMode === "edit"}
              <div class="wf-add">
                <input
                  list="wf-symbol-list"
                  placeholder="Tag lub adres (np. Start_PB, I0, Q4, R20, MR3)"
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
                  onclick={() => addItem(table.id, section.id)}>+ Dodaj zmienną</button
                >
              </div>
            {/if}
          </section>
        {/each}
      </div>
    </div>
  {:else}
    <p class="wf-empty-page">Brak tabel Watch/Force. Kliknij „+ Nowa tabela”.</p>
  {/if}
</div>

{#if forceDlg}
  <div
    class="force-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) forceDlg = null;
    }}
    onkeydown={onForceKey}
  >
    <div class="force-dlg" role="dialog" aria-modal="true" aria-labelledby="wf-force-title">
      <header class="force-hdr">
        <h3 id="wf-force-title">Force value</h3>
        <button type="button" class="force-x" onclick={() => (forceDlg = null)} title="Zamknij"
          >×</button
        >
      </header>
      <div class="force-body">
        <div class="force-id">
          <span class="force-addr">{forceDlg.address}</span>
          <span class="force-label">{forceDlg.label}</span>
        </div>
        {#if forceDlg.desc}<p class="force-desc">{forceDlg.desc}</p>{/if}
        <label class="force-field">
          <span>Nowa wartość (0…65535)</span>
          <input
            class="force-input"
            type="text"
            inputmode="numeric"
            autocomplete="off"
            spellcheck="false"
            bind:this={forceInputEl}
            bind:value={forceDlg.draft}
            onkeydown={onForceKey}
          />
        </label>
        {#if forceDlg.error}<p class="force-err">{forceDlg.error}</p>{/if}
      </div>
      <footer class="force-ftr">
        <button type="button" class="tia-btn" onclick={() => (forceDlg = null)}>Anuluj</button>
        <button type="button" class="tia-btn tia-btn-primary" onclick={() => void applyForce()}
          >Zastosuj</button
        >
      </footer>
    </div>
  </div>
{/if}

<style>
  .wf-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--tia-paper);
  }
  .wf-mode-bar {
    display: flex;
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
  .wf-view.work-mode .wf-cell {
    padding: 4px 6px;
    gap: 2px;
  }
  .wf-view.work-mode .wf-sec-head {
    padding: 3px 8px;
    min-height: 24px;
  }
  .wf-view.work-mode .wf-sec-title {
    font-size: 11px;
  }
  .wf-view.work-mode .wf-tabs {
    padding-top: 3px;
  }
  .wf-view.work-mode .wf-tab {
    padding: 3px 10px;
  }
  .wf-sec-title {
    font-weight: 700;
    color: var(--tia-blue-dark);
    font-size: 12px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-sec-head.sec-hidden {
    background: var(--bg-hover);
  }
  .wf-sec-head .wf-mini {
    margin-left: 4px;
  }
  .wf-sec-head .wf-collapse-btn {
    margin-left: auto;
    min-width: 46px;
    text-align: center;
  }
  .wf-sec-head .wf-collapse-btn + .wf-mini {
    margin-left: 4px;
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
  .wf-sec-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
    padding: 5px 8px;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--tia-border-light);
    min-width: 0;
  }
  .wf-sec-name {
    flex: 1 1 110px;
    max-width: 340px;
    min-width: 0;
    font-weight: 700;
    color: var(--tia-blue-dark);
    border-color: transparent;
    background: transparent;
  }
  .wf-sec-name:focus {
    background: var(--bg-card);
    border-color: var(--tia-blue-mid);
  }
  .wf-sec-count {
    font-size: 10px;
    color: var(--tia-muted);
  }
  .wf-mini {
    margin-left: auto;
    border: 1px solid var(--tia-border-light);
    background: var(--bg-card);
    color: var(--tia-muted);
    border-radius: 2px;
    padding: 2px 7px;
    font-size: 11px;
  }
  .wf-mini:hover {
    border-color: var(--tia-fault);
    color: var(--tia-fault);
  }
  .wf-grid {
    display: grid;
    align-items: stretch;
  }
  .wf-cell {
    min-width: 0;
    overflow: hidden;
    border: 0;
    border-right: 1px solid var(--tia-border-light);
    border-bottom: 1px solid var(--tia-border-light);
    padding: 6px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    box-sizing: border-box;
    background: var(--bg-card);
  }
  .wf-cell.invalid {
    background: var(--red-soft);
    color: var(--tia-fault);
  }
  .wf-line1 {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 3px 5px;
    min-width: 0;
  }
  .wf-addr {
    font-family: var(--font-mono);
    font-weight: 800;
    color: var(--tia-blue-dark);
    font-size: 11px;
    flex-shrink: 0;
  }
  .wf-tag {
    font-family: var(--font-mono);
    font-weight: 700;
    color: var(--purple);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-del {
    margin-left: auto;
    border: none;
    background: none;
    color: var(--border);
    font-size: 15px;
    line-height: 1;
    padding: 0 2px;
    flex-shrink: 0;
  }
  .wf-del:hover {
    color: var(--tia-fault);
  }
  .wf-value {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
    flex-shrink: 0;
    max-width: 100%;
  }
  .wf-num {
    font-family: var(--font-mono);
    font-size: 15px;
    color: var(--tia-text);
  }
  .wf-btn {
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
    border-radius: 2px;
    font-size: 10px;
    padding: 2px 6px;
  }
  .wf-btn:hover {
    border-color: var(--tia-blue-mid);
  }
  .wf-hand {
    font-size: 13px;
    line-height: 1;
    cursor: default;
    user-select: none;
  }
  .wf-cell.readonly {
    background: var(--bg-hover);
    box-shadow: inset 0 0 0 1px transparent;
    cursor: not-allowed;
  }
  .wf-cell.readonly.colored {
    /* No border-style/width changes here: blinking colour must not resize the cell. */
    filter: saturate(0.68) brightness(0.92);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
  .wf-view.work-mode .wf-value {
    order: -2;
    margin-right: 2px;
  }
  .wf-view.work-mode .wf-tag {
    order: -1;
    flex: 1;
  }
  .wf-view.work-mode .wf-addr {
    order: 0;
    font-size: 10px;
    opacity: 0.72;
  }
  .wf-cell.readonly:not(.colored) .wf-addr,
  .wf-cell.readonly:not(.colored) .wf-tag,
  .wf-cell.readonly:not(.colored) .wf-desc,
  .wf-cell.readonly:not(.colored) .wf-num,
  .wf-cell.readonly:not(.colored) .wf-value {
    color: var(--text-faint);
  }
  .wf-cell.readonly .wf-bit {
    background: var(--bg-card-2);
    border: 1px dashed var(--border);
    color: var(--text-faint);
    cursor: not-allowed;
    opacity: 0.85;
  }
  .wf-cell.readonly.colored .wf-bit {
    background: var(--bg-hover);
    border-color: currentColor;
    color: inherit;
    opacity: 0.7;
  }
  .wf-cell.readonly.colored .wf-addr,
  .wf-cell.readonly.colored .wf-tag,
  .wf-cell.readonly.colored .wf-desc,
  .wf-cell.readonly.colored .wf-num {
    opacity: 0.85;
  }
  .wf-bit {
    min-width: 34px;
    height: 24px;
    border: 1px solid var(--tia-border);
    border-radius: 3px;
    background: var(--bg-card-2);
    font-family: var(--font-mono);
    font-weight: 800;
    font-size: 12px;
    color: var(--text-strong);
  }
  .wf-bit.on {
    background: var(--tia-online);
    border-color: #1e7a42;
    color: var(--accent-contrast);
  }
  .wf-bit.ro {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .wf-desc {
    font-size: 10px;
    color: var(--tia-muted);
    line-height: 1.25;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    min-height: 12px;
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
  .wf-invalid {
    font-size: 11px;
    font-weight: 600;
  }
  .wf-palette {
    margin: 8px 12px 0;
    border: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    border-radius: 2px;
    flex-shrink: 0;
    font-size: 12px;
  }
  .wf-palette > summary {
    cursor: pointer;
    padding: 6px 10px;
    font-weight: 700;
    color: var(--tia-blue-dark);
    user-select: none;
  }
  .wf-palette-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px 10px;
    max-height: 210px;
    overflow: auto;
  }
  .wf-color-card {
    width: 180px;
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 5px 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    box-shadow: 0 1px 2px var(--shadow-md);
  }
  .wf-color-top {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .wf-color-name {
    flex: 1;
    min-width: 0;
    font-size: 11px;
    font-weight: 700;
    border-color: transparent;
    background: var(--bg-card);
    color: var(--text);
    padding: 2px 4px;
  }
  .wf-color-del {
    border: none;
    background: var(--border);
    color: inherit;
    border-radius: 2px;
    width: 18px;
    height: 18px;
    line-height: 1;
    font-weight: 700;
    padding: 0;
    flex-shrink: 0;
  }
  .wf-color-del:hover {
    background: var(--bg-overlay);
  }
  .wf-color-sample {
    font-weight: 800;
    font-size: 12px;
    padding: 2px 4px;
    border-radius: 2px;
    background: var(--bg-card-2);
  }
  .wf-color-pickers {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .wf-color-pickers label {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 10px;
    font-weight: 600;
  }
  .wf-color-pickers input[type="color"] {
    width: 26px;
    height: 20px;
    border: 1px solid var(--border-strong);
    padding: 1px;
    background: var(--bg-card);
    cursor: pointer;
  }
  .wf-color-add {
    align-self: center;
  }
  .wf-order {
    display: inline-flex;
    gap: 2px;
    align-items: center;
  }
  .wf-ord {
    border: 1px solid var(--tia-border-light);
    background: var(--bg-card);
    color: var(--tia-blue-dark);
    border-radius: 2px;
    width: 18px;
    height: 18px;
    line-height: 1;
    font-size: 10px;
    font-weight: 700;
    padding: 0;
    flex-shrink: 0;
  }
  .wf-ord:hover:not(:disabled) {
    background: var(--tia-select);
    border-color: var(--tia-blue-mid);
  }
  .wf-ord:disabled {
    opacity: 0.3;
  }
  .wf-item-order {
    margin-left: auto;
  }
  .wf-config {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
    margin-top: 1px;
    min-width: 0;
  }
  .wf-config label {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 3px;
    min-width: 0;
    max-width: 100%;
  }
  .wf-cfg-label {
    font-size: 9px;
    color: var(--tia-muted);
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  .wf-config select {
    font-size: 10px;
    padding: 1px 2px;
    min-width: 0;
    max-width: min(110px, 100%);
    border-color: var(--tia-border-light);
    background: var(--bg-card-2);
    color: var(--tia-text);
  }
  .wf-config select:focus {
    background: var(--bg-card);
  }
  .wf-cell.colored {
    border-color: var(--border-strong);
  }
  .wf-cell.colored .wf-addr,
  .wf-cell.colored .wf-tag,
  .wf-cell.colored .wf-desc,
  .wf-cell.colored .wf-num,
  .wf-cell.colored .wf-cfg-label {
    color: inherit;
  }
  .wf-cell.colored .wf-bit,
  .wf-cell.colored .wf-btn {
    background: var(--bg-active);
    border-color: currentColor;
    color: inherit;
  }
  .wf-cell.colored .wf-bit.on {
    background: var(--border-strong);
    border-color: currentColor;
    color: inherit;
  }
  .wf-cell.colored .wf-del {
    color: inherit;
    opacity: 0.75;
  }
  .wf-cell.colored .wf-ord {
    background: var(--bg-hover);
    color: inherit;
    border-color: currentColor;
  }
  .wf-cell.colored .wf-config select {
    color: var(--text);
    background: var(--bg-card);
  }
  .force-backdrop {
    position: fixed;
    inset: 0;
    z-index: 2000;
    background: var(--bg-overlay);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .force-dlg {
    width: min(360px, 100%);
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 4px;
    box-shadow: 0 8px 28px var(--shadow-lg);
    overflow: hidden;
  }
  .force-hdr {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    background: linear-gradient(180deg, #2563eb, #1d4ed8);
    color: var(--accent-contrast);
  }
  .force-hdr h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 700;
  }
  .force-x {
    border: none;
    background: transparent;
    color: var(--accent-contrast);
    font-size: 18px;
    line-height: 1;
    cursor: pointer;
    padding: 0 4px;
  }
  .force-body {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .force-id {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .force-addr {
    font-family: Consolas, monospace;
    font-weight: 800;
    font-size: 14px;
    color: var(--accent-text);
  }
  .force-label {
    font-family: Consolas, monospace;
    font-weight: 700;
    font-size: 12px;
    color: var(--purple);
  }
  .force-desc {
    margin: 0;
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.35;
  }
  .force-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-strong);
  }
  .force-input {
    font-family: Consolas, monospace;
    font-size: 18px;
    font-weight: 700;
    padding: 8px 10px;
    border: 2px solid var(--accent);
    border-radius: 3px;
    text-align: right;
  }
  .force-err {
    margin: 0;
    font-size: 11px;
    color: var(--red-text);
    font-weight: 600;
  }
  .force-ftr {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 8px 12px 12px;
    border-top: 1px solid var(--bg-card-2);
    background: var(--bg-card-2);
  }


  .wf-sec-head {
    position: relative;
  }
  .wf-sec-more {
    position: relative;
    display: inline-flex;
    margin-left: 2px;
  }
  .wf-sec-head .wf-sec-more .wf-more-btn {
    margin-left: 0;
    min-width: 24px;
    padding: 1px 6px;
    font-weight: 800;
    letter-spacing: 0.05em;
  }
  .wf-sec-menu {
    position: absolute;
    right: 0;
    top: calc(100% + 3px);
    z-index: 40;
    min-width: 155px;
    padding: 4px;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 7px;
    box-shadow: var(--shadow-lg);
    display: flex;
    flex-direction: column;
  }
  .wf-sec-menu button {
    border: none;
    background: transparent;
    color: var(--text);
    text-align: left;
    padding: 5px 8px;
    border-radius: 5px;
    font-size: 11px;
    white-space: nowrap;
  }
  .wf-sec-menu button:hover:not(:disabled) {
    background: var(--accent);
    color: #fff;
  }
  .wf-sec-menu-sep {
    height: 1px;
    margin: 3px 4px;
    background: var(--border-subtle);
  }
</style>
