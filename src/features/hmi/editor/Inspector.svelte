<script lang="ts">
  /** What is chosen on the screen, field by field. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { s7 } from "../../sim7/s7.svelte";
  import { drawingOf } from "../drawing/Art.svelte";
  import { editor } from "./editor.svelte";
  import { boxOf, columnsOf, usedBy, type Side } from "../hmi";
  import Rules from "./Rules.svelte";
  import { keyOf, plain, SURE, sureOf } from "../signals";
  import { sets } from "./sets.svelte";
  import { signs } from "../drawing/signs.svelte";
  import { layersOf } from "../drawing/svg";
  import type { Action, Do, HmiItem } from "../types";
  import VarInput from "./VarInput.svelte";

  let { onsymbol }: { onsymbol: (id: string) => void } = $props();

  const item = $derived(editor.one);
  const symbol = $derived(editor.symbols.get(item?.use ?? ""));
  const box = $derived(item ? boxOf(item, editor.symbols) : null);
  const layers = $derived.by(() => {
    if (item?.kind !== "symbol" || !symbol) return [];
    const d = drawingOf(symbol.svg);
    return "error" in d ? [] : layersOf(d.art);
  });
  const set = (more: Partial<HmiItem>) => item && editor.set(item.id, more);
  const number = (e: Event & { currentTarget: HTMLInputElement }) => (Number.isFinite(e.currentTarget.valueAsNumber) ? e.currentTarget.valueAsNumber : undefined);

  const ACTIONS: [Do | "", string][] = [
    ["", "nic"],
    ["hold", t("naciska, dopóki trzymasz (przycisk)")],
    ["toggle", t("przełącza bit")],
    ["set", t("wpisuje wartość")],
    ["apply", t("ustawia zestaw zmiennych")],
    ["screen", t("otwiera ekran")],
    ["launch", t("uruchamia rozruch linii")],
  ];
  function act(what: Do | "") {
    if (!item) return;
    set({ action: what ? { do: what, to: what === "screen" ? (editor.screens.find((s) => s !== editor.screen)?.id ?? "") : what === "launch" ? "" : what === "apply" ? (sets.all[0]?.id ?? sets.create(item.label || t("Ustaw zmienne"))) : (["screen", "apply"].includes(item.action?.do ?? "") ? "" : (item.action?.to ?? "")), value: "" } : undefined });
  }
  const action = (more: Partial<Action>) => item?.action && set({ action: { ...item.action, ...more } });
  const SIDES: [Side, string][] = [["left", t("Do lewej")], ["center", t("Środek ↔")], ["right", t("Do prawej")], ["top", t("Do góry")], ["middle", t("Środek ↕")], ["bottom", t("Do dołu")]];
  const KINDS: Record<HmiItem["kind"], string> = { symbol: "Symbol", text: t("Tekst"), value: t("Wartość"), track: t("Tor"), signals: t("Grupa sygnałów") };
</script>

{#snippet num(label: string, value: number | undefined, change: (n: number | undefined) => void, step = 1)}
  <label>{label}<input type="number" {step} value={value ?? ""} onchange={(e) => change(number(e))} /></label>
{/snippet}

<aside aria-label={t("Właściwości")}>
  {#if item && box}
    <h3>{KINDS[item.kind]} <code>{item.id}</code></h3>
    <label class="wide">{t("Nazwa")}<input type="text" value={item.name ?? ""} onchange={(e) => set({ name: e.currentTarget.value })} /></label>
    <div class="grid">
      {@render num("X", item.x, (n) => n !== undefined && set({ x: n }))}
      {@render num("Y", item.y, (n) => n !== undefined && set({ y: n }))}
      {#if item.kind === "symbol"}
        {@render num(t("Szer."), box.w, (n) => n && n > 0 && set({ w: n }))}
        {@render num(t("Wys."), box.h, (n) => n && n > 0 && set({ h: n }))}
      {/if}
      {#if item.kind !== "track" && item.kind !== "signals"}{@render num(t("Obrót °"), item.turn ?? 0, (n) => set({ turn: n || undefined }), 15)}{/if}
    </div>

    {#if item.kind === "symbol"}
      <section>
        <h4>{t("Rysunek")}</h4>
        <label class="wide">{t("Symbol")}
          <select value={item.use} onchange={(e) => set({ use: e.currentTarget.value, w: undefined, h: undefined })}>
            {#each [...editor.symbols.values()] as s (s.id)}<option value={s.id}>{s.name || s.id}</option>{/each}
            {#if !symbol}<option value={item.use}>{t("{0} (nie ma go)", item.use)}</option>{/if}
          </select>
        </label>
        {#if symbol}
          {@const n = usedBy(editor.hmi, symbol.id)}
          <div class="buttons">
            <button type="button" class="tia-btn" title={t("Zmienia wszystkie elementy z tym symbolem")} onclick={() => onsymbol(symbol.id)}><Icon name="edit" size={12} /> {t("Edytuj symbol{0}", n > 1 ? t(" (zmieni {0} elementów)", n) : "")}</button>
            {#if n > 1}<button
                type="button"
                class="tia-btn"
                onclick={() => {
                  const own = editor.ownSymbol(item);
                  if (own) onsymbol(own.id);
                }}>{t("Zmień tylko ten")}</button
              >{/if}
          </div>
        {/if}
        <label class="wide">{t("Podpis")}<input type="text" value={item.label ?? ""} onchange={(e) => set({ label: e.currentTarget.value })} /></label>
      </section>
      <section>
        <h4>{t("Na co reaguje")}</h4>
        {#each symbol?.params ?? [] as p (p)}
          <div class="wide"><span>{p}</span><VarInput value={item.with?.[p] ?? ""} label={t("Warunek {0}", p)} onchange={(v) => set({ with: Object.fromEntries(Object.entries({ ...item.with, [p]: v }).filter(([, x]) => x)) })} /></div>
        {/each}
        {#if s7.plan?.drives?.length}
          <label class="wide">{t("Napęd")}
            <select value={item.drive ?? ""} onchange={(e) => set({ drive: e.currentTarget.value })}>
              <option value="">{t("(żaden)")}</option>
              {#each s7.plan.drives as d (d.name)}<option value={d.name}>{d.name}</option>{/each}
              {#if item.drive && !s7.plan.drives.some((d) => d.name === item.drive)}<option value={item.drive}>{t("{0} (nie ma go w instalacji)", item.drive)}</option>{/if}
            </select>
          </label>
        {/if}
      </section>
    {:else if item.kind === "text"}
      <label class="wide top">{t("Tekst")}<textarea rows="3" value={item.text ?? ""} onchange={(e) => set({ text: e.currentTarget.value })}></textarea></label>
    {:else if item.kind === "value"}
      <section>
        <h4>{t("Co pokazuje")}</h4>
        <div class="wide"><span>{t("Zmienna")}</span><VarInput single value={item.value ?? ""} label={t("Pokazywana zmienna")} onchange={(value) => set({ value })} /></div>
        <div class="grid">
          <label>{t("Jednostka")}<input type="text" value={item.unit ?? ""} onchange={(e) => set({ unit: e.currentTarget.value })} /></label>
          {@render num(t("Po przecinku"), item.decimals, (n) => set({ decimals: n === undefined ? undefined : Math.min(6, Math.max(0, Math.round(n))) }))}
        </div>
      </section>
    {:else if item.kind === "signals"}
      <section>
        <h4>{t("Sygnały ({0})", item.signals?.length ?? 0)}</h4>
        {#if item.proposed}<p>{t("To propozycja. Sprawdź ją i zatwierdź; przesunięcie albo inna zmiana też ją zatwierdza.")}</p><div class="buttons"><button type="button" class="tia-btn tia-btn-primary" onclick={() => editor.approve(new Set([item.id]))}>{t("Zatwierdź grupę")}</button></div>{/if}
        <label class="wide">{t("Podpis")}<input type="text" value={item.label ?? ""} onchange={(e) => set({ label: e.currentTarget.value })} /></label>
        <div class="grid">{@render num(t("Kolumny"), columnsOf(item), (n) => set({ columns: n ? Math.min(64, Math.max(1, Math.round(n))) : undefined }))}</div>
        <ul class="signals">
          {#each item.signals ?? [] as m (m.to)}
            {@const s = signs.signal(m.to)}
            <li>
              <span title={s?.comment}>{plain(m.to)} <small>{s?.address ?? t("nie ma go w programie")}{sureOf(s, m) ? t(" · safety: {0}", SURE()[sureOf(s, m)]) : ""}</small></span>
              <button type="button" class="tia-btn" aria-label={t("Usuń {0} z grupy", plain(m.to))} title={t("Wraca do „Bez miejsca”")} onclick={() => ((item.signals?.length ?? 0) > 1 ? set({ signals: item.signals?.filter((x) => keyOf(x.to) !== keyOf(m.to)) }) : editor.remove())}>×</button>
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      <section>
        <h4>{t("Tor instalacji")}</h4>
        <label class="wide">{t("Tor")}
          <select value={item.track ?? ""} onchange={(e) => set({ track: e.currentTarget.value })}>
            <option value="">{t("(żaden)")}</option>
            {#each s7.plan?.tracks ?? [] as t (t.name)}<option value={t.name}>{t.name}</option>{/each}
          </select>
        </label>
        <label class="wide">{t("Wózek")}
          <select value={item.carrier || "carrier"} onchange={(e) => set({ carrier: e.currentTarget.value === "carrier" ? "" : e.currentTarget.value })}>
            {#each [...editor.symbols.values()] as s (s.id)}<option value={s.id}>{s.name || s.id}</option>{/each}
          </select>
        </label>
        <div class="grid">{@render num(t("Grubość"), item.width ?? 8, (n) => set({ width: n }))}</div>
        <label class="wide">{t("Podpis")}<input type="text" value={item.label ?? ""} onchange={(e) => set({ label: e.currentTarget.value })} /></label>
        <p>{t("Dwuklik na torze dodaje punkt, dwuklik na punkcie go usuwa. Czujniki, stopery i wózki pochodzą ze strony Instalacja.")}</p>
      </section>
    {/if}

    {#if item.kind !== "track" && item.kind !== "signals"}
      <div class="grid">
        {@render num(t("Pismo"), item.size ?? (item.kind === "symbol" ? 12 : 14), (n) => set({ size: n }))}
        <label>{t("Kolor pisma")}<input type="color" value={/^#[\da-f]{6}$/i.test(item.color ?? "") ? item.color : "#1f2937"} oninput={(e) => set({ color: e.currentTarget.value })} /></label>
        {#if item.kind !== "symbol"}
          <label>{t("Do strony")}
            <select value={item.align || "start"} onchange={(e) => set({ align: e.currentTarget.value as HmiItem["align"] })}><option value="start">{t("lewej")}</option><option value="middle">{t("środka")}</option><option value="end">{t("prawej")}</option></select>
          </label>
        {/if}
      </div>
    {/if}

    {#if item.kind !== "signals"}
    <section>
      <h4>{t("Kliknięcie")}</h4>
      <select aria-label={t("Co robi kliknięcie")} value={item.action?.do ?? ""} onchange={(e) => act(e.currentTarget.value as Do | "")}>
        {#each ACTIONS as [k, label] (k)}<option value={k}>{label}</option>{/each}
      </select>
      {#if item.action?.do === "screen"}
        <label class="wide">{t("Ekran")}
          <select value={item.action.to} onchange={(e) => action({ to: e.currentTarget.value })}>{#each editor.screens as s (s.id)}<option value={s.id}>{s.name || s.id}</option>{/each}</select>
        </label>
      {:else if item.action?.do === "apply"}
        <label class="wide">{t("Zestaw")}
          <select value={item.action.to} onchange={(e) => action({ to: e.currentTarget.value })}>
            {#each sets.all as s (s.id)}<option value={s.id}>{s.name || s.id}</option>{/each}
            {#if !sets.one(item.action.to)}<option value={item.action.to}>{item.action.to || t("(żaden)")}</option>{/if}
          </select>
        </label>
        <div class="buttons">
          <button type="button" class="tia-btn" disabled={!sets.one(item.action.to)} onclick={() => signs.openSet(item.action?.to ?? "")}><Icon name="edit" size={12} /> {t("Zmienne zestawu…")}</button>
          <button
            type="button"
            class="tia-btn"
            onclick={() => {
              const to = sets.create(item.label || t("Nowy zestaw"));
              if (!to) return;
              action({ to });
              signs.openSet(to);
            }}><Icon name="plus" size={12} /> {t("Nowy zestaw")}</button
          >
        </div>
      {:else if item.action && item.action.do !== "launch"}
        <div class="wide"><span>{t("Zmienna")}</span><VarInput single value={item.action.to ?? ""} label={t("Zmienna dla kliknięcia")} onchange={(to) => action({ to })} /></div>
        {#if item.action.do === "set"}<label class="wide">{t("Wartość")}<input type="text" value={item.action.value ?? ""} onchange={(e) => action({ value: e.currentTarget.value.trim() })} /></label>{/if}
        {#if item.action.do === "hold"}<label class="check"><input type="checkbox" checked={item.action.value === "FALSE"} onchange={(e) => action({ value: e.currentTarget.checked ? "FALSE" : "" })} /> {t("styk rozwierny (naciśnięty = FALSE)")}</label>{/if}
      {/if}
    </section>

    <section>
      <h4>{t("Własne reguły tego elementu")}</h4>
      <Rules rules={item.rules ?? []} {layers} drive={!!item.drive} onchange={(rules) => set({ rules })} />
    </section>
    {/if}
  {:else if editor.chosen.size > 1}
    <h3>{t("Zaznaczone: {0}", editor.chosen.size)}</h3>
    <div class="buttons">{#each SIDES as [side, label] (side)}<button type="button" class="tia-btn" onclick={() => editor.align(side)}>{label}</button>{/each}</div>
  {:else if editor.screen}
    {@const s = editor.screen}
    <h3>{t("Ekran")} <code>{s.id}</code></h3>
    <label class="wide">{t("Nazwa")}<input type="text" value={s.name ?? ""} onchange={(e) => editor.setScreen({ name: e.currentTarget.value })} /></label>
    <div class="grid">
      {@render num(t("Szerokość"), s.width, (n) => n && n >= 100 && n <= 10_000 && editor.setScreen({ width: n }), 10)}
      {@render num(t("Wysokość"), s.height, (n) => n && n >= 100 && n <= 10_000 && editor.setScreen({ height: n }), 10)}
      <label>{t("Tło")}<input type="color" value={/^#[\da-f]{6}$/i.test(s.back ?? "") ? s.back : "#eef1f4"} oninput={(e) => editor.setScreen({ back: e.currentTarget.value })} /></label>
    </div>
    <p>{t("Kliknij element na ekranie, aby go zmienić. Shift dodaje do zaznaczenia, Alt wyłącza przyciąganie do siatki, strzałki przesuwają.")}</p>
  {/if}
  {#if editor.chosen.size}
    <div class="buttons foot">
      <button type="button" class="tia-btn" onclick={() => editor.duplicate()}><Icon name="copy" size={12} /> {t("Powiel")}</button>
      <button type="button" class="tia-btn" onclick={() => editor.order(true)}>{t("Na wierzch")}</button>
      <button type="button" class="tia-btn" onclick={() => editor.order(false)}>{t("Pod spód")}</button>
      <button type="button" class="tia-btn" onclick={() => editor.remove()}><Icon name="trash" size={12} /> {t("Usuń")}</button>
    </div>
  {/if}
</aside>

<style>
  aside {
    flex: 0 0 310px;
    padding: 10px 12px 24px;
    overflow-y: auto;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: 12px;
  }
  h3 {
    margin: 0 0 8px;
    font-size: 13px;
  }
  h3 code {
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 400;
  }
  h4 {
    margin: 0 0 6px;
    font-size: 12px;
  }
  section {
    display: grid;
    gap: 6px;
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px 10px;
    margin-top: 6px;
  }
  .grid label {
    display: grid;
    gap: 2px;
    color: var(--text-muted);
  }
  .grid input {
    width: 100%;
  }
  input[type="color"] {
    padding: 2px;
  }
  .wide {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--text-muted);
  }
  .wide > :global(:last-child) {
    flex: 1;
    min-width: 0;
    margin-left: auto;
  }
  .wide > span {
    flex: 0 0 60px;
  }
  .top {
    align-items: start;
    margin-top: 8px;
  }
  .check {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .foot {
    margin-top: 14px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .signals {
    display: grid;
    gap: 3px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .signals li {
    display: flex;
    gap: 6px;
    justify-content: space-between;
  }
  .signals span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .signals small {
    color: var(--text-muted);
  }
  p {
    margin: 8px 0 0;
    color: var(--text-muted);
    font-size: 11.5px;
    line-height: 1.45;
  }
</style>
