<script lang="ts">
  /** What TIA Portal can read out of the imported project, write into files, or compare. */
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { tia } from "./tia.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { TABLES } from "../mirror/data/tables";
  import { languageName } from "../mirror/texts";
  import type { PlcInterface } from "../../shared/types/mirror";
  import { originOf } from "./refresh";
  import TiaBusy from "./TiaBusy.svelte";
  import TiaLog from "./TiaLog.svelte";

  const READ: { key: string; title: string; about: string }[] = [
    { key: "references", title: t("Odsyłacze"), about: t("Gdzie co jest używane i co jest nieużywane, według TIA. Duży projekt: około pół godziny.") },
    { key: "sums", title: t("Sumy kontrolne bloków"), about: t("Dowód, że od odbioru nic się nie zmieniło.") },
    { key: "safety", title: t("Safety"), about: t("Ustawienia, grupy czasowe i sygnatury bloków F.") },
    { key: "technology", title: t("Obiekty technologiczne"), about: t("Osie i regulatory z parametrami.") },
    { key: "alarms", title: t("Alarmy sterownika"), about: t("Teksty alarmów i listy tekstów.") },
  ];
  const WRITE: { key: string; title: string; about: string }[] = [
    { key: "aml", title: t("EPLAN i inne CAD (AML)"), about: t("Urządzenia, moduły i adresy; duży projekt kilka minut.") },
    { key: "texts", title: t("Teksty do tłumaczenia (Excel)"), about: t("Po jednym pliku na język; duży projekt kilkanaście minut na każdy.") },
    { key: "archive", title: t("Archiwum projektu (.zapNN)"), about: t("Cały projekt w jednym pliku, z datą w nazwie.") },
  ];
  let read = $state<Record<string, boolean>>({ sums: true, safety: true, technology: true, alarms: true });
  let write = $state<Record<string, boolean>>({ archive: true });
  let ways = $state.raw<PlcInterface[] | null>(null);
  let way = $state(0);
  let language = $state("");
  const chosen = (of: Record<string, boolean>) => Object.keys(of).filter((k) => of[k]);
  const busy = $derived(!!tia.busy);
  const path = $derived(mirror.index?.path ?? "");
  const origin = $derived(originOf(path));
  const open = $derived(origin.processId > 0);
  const tables = $derived(mirror.index?.tables ?? []);

  $effect(() => {
    void tia.refreshQuietly();
  });

  async function run(what: string[]) {
    const id = mirror.id;
    const done = await tia.tools(id, origin, what, language);
    if (done && mirror.id === id) mirror.replace(done.kept.id, done.kept.mirror);
  }
  async function find() {
    ways = await tia.interfaces(origin);
    // A real card before the simulated and virtual ones.
    way = Math.max(0, (ways ?? []).findIndex((w) => /PN\/IE/i.test(w.mode) && !/PLCSIM|Virtual|Hyper-V|VMware|WAN Miniport/i.test(w.pc)));
  }
  async function compare() {
    const one = ways?.[way];
    const id = mirror.id;
    if (!one) return;
    const done = await tia.compareOnline(id, origin, one);
    if (!done || mirror.id !== id) return;
    mirror.replace(done.kept.id, done.kept.mirror);
    mirror.open({ key: "table:online", label: TABLES().online!.title });
  }
</script>

{#snippet choices(list: typeof READ, of: Record<string, boolean>)}
  {#each list as tool (tool.key)}
    <label><input type="checkbox" bind:checked={of[tool.key]} disabled={busy} /> <span><strong>{tool.title}</strong> <small>{tool.about}</small></span></label>
  {/each}
{/snippet}

<div class="tia-page-header">
  <div>
    <h1>{t("Narzędzia TIA")}</h1>
    <p>{open ? t("Praca na projekcie otwartym w TIA Portal") : t("TIA Portal otworzy plik w tle, bez zapisu")}: {path}</p>
  </div>
</div>
<div class="body">
  <TiaBusy />
  {#if tia.error}<p class="fault" role="alert">{tia.error}</p>{/if}
  {#if tables.length}
    <section>
      <h2>{t("Wyniki")}</h2>
      <div class="results">
        {#each tables as tool (tool.key)}
          <button type="button" onclick={() => mirror.open({ key: `table:${tool.key}`, label: TABLES()[tool.key]?.title ?? tool.key })}>
            <strong>{TABLES()[tool.key]?.title ?? tool.key}</strong>
            <span>{t("{0} wierszy", tool.count ?? 0)}</span>
            <small>{new Date(tool.madeAt).toLocaleString(localeTag())}</small>
          </button>
        {/each}
      </div>
    </section>
  {/if}
  <section>
    <h2>{t("Odczytaj do importu")}</h2>
    {@render choices(READ, read)}
    <button type="button" class="tia-btn tia-btn-primary" disabled={busy || !chosen(read).length} onclick={() => run(chosen(read))}><Icon name="download" size={13} /> {t("Odczytaj zaznaczone")}</button>
  </section>
  <section>
    <h2>{t("Zapisz do plików")}</h2>
    {@render choices(WRITE, write)}
    {#if write.texts && mirror.languages.length > 1}
      <label class="line">
        {t("Język tłumaczenia")}
        <select bind:value={language} disabled={busy}>
          <option value="">{t("wszystkie")}</option>
          {#each mirror.languages as l (l)}<option value={l}>{languageName(l)}</option>{/each}
        </select>
      </label>
    {/if}
    <button type="button" class="tia-btn tia-btn-primary" disabled={busy || !chosen(write).length} onclick={() => run(chosen(write))}><Icon name="save" size={13} /> {t("Wybierz folder i zapisz…")}</button>
  </section>
  <section>
    <h2>{t("Porównaj ze sterownikiem")}</h2>
    <p>{t("Połączy się z prawdziwym sterownikiem, odczyta jego program i pokaże różnice. Niczego tam nie zapisuje i nie zatrzymuje.")}</p>
    {#if ways?.length}
      <label class="line">
        {t("Karta sieciowa")}
        <select bind:value={way} disabled={busy}>
          {#each ways as w, i (i)}<option value={i}>{t("{0} przez {1} ({2}, {3}{4})", w.cpu, w.pc, w.mode, w.target, w.addresses.length ? `, ${w.addresses.join(", ")}` : "")}</option>{/each}
        </select>
      </label>
      <button type="button" class="tia-btn tia-btn-primary" disabled={busy} onclick={compare}><Icon name="swap" size={13} /> {t("Połącz i porównaj")}</button>
    {:else}
      {#if ways}<p>{t("TIA Portal nie widzi żadnej karty sieciowej do tego sterownika.")}</p>{/if}
      <button type="button" class="tia-btn" disabled={busy} onclick={find}><Icon name="search" size={13} /> {t("Znajdź karty sieciowe")}</button>
    {/if}
  </section>
  <section>
    <h2>{t("Wczytaj do projektu w TIA")}</h2>
    <p>
      {open
        ? t("Zmieni projekt otwarty w TIA Portal, ale go nie zapisze: sprawdź zmiany w TIA i dopiero wtedy zapisz. Urządzenia, które już są, nie zostaną nadpisane.")
        : t("Najpierw otwórz ten projekt w TIA Portal.")}
    </p>
    <div class="row">
      <button type="button" class="tia-btn" disabled={busy || !open} onclick={() => void tia.take(origin, "texts")}><Icon name="upload" size={13} /> {t("Przetłumaczone teksty (Excel)…")}</button>
      <button type="button" class="tia-btn" disabled={busy || !open} onclick={() => void tia.take(origin, "aml")}><Icon name="upload" size={13} /> {t("Urządzenia z EPLAN (AML)…")}</button>
    </div>
  </section>
  <TiaLog />
</div>

<style>
  .body {
    display: grid;
    gap: 12px;
    max-width: 980px;
    padding: 14px 16px 24px;
    font-size: 12.5px;
  }
  section {
    display: grid;
    gap: 9px;
    justify-items: start;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-card);
  }
  h2,
  p {
    margin: 0;
  }
  h2 {
    font-size: 13.5px;
  }
  label {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  small,
  p {
    color: var(--text-muted);
  }
  label input {
    min-height: 0;
    margin: 2px 0 0;
  }
  .line {
    align-items: center;
  }
  .line select {
    max-width: 640px;
  }
  .row,
  .results {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .results button {
    display: grid;
    gap: 2px;
    min-width: 170px;
    padding: 9px 12px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: var(--bg-card-2);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .results button:hover {
    border-color: var(--accent);
  }
  .fault {
    padding: 10px 14px;
    border: 1px solid var(--red);
    border-radius: 8px;
    color: var(--red-text);
  }
</style>
