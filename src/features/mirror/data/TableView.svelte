<script lang="ts">
  /** A table that TIA Portal has made for this import. */
  import Button from "../../../shared/components/Button.svelte";
  import { localeTag, t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { api } from "../../../shared/ipc/api";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { mirror } from "../mirror.svelte";
  import { cell, networkOf, sinceBase, TABLES, type State } from "./tables";
  import type { MirrorTable } from "../../../shared/types/mirror";

  let { name }: { name: string } = $props();
  let table = $state.raw<MirrorTable | null>(null);
  let error = $state("");
  let search = $state("");
  let changed = $state(false);
  let bar = $state(0);
  $effect(() => {
    const { id } = mirror;
    table = null;
    void api.tiaMirrorTable(id, name).then((res) => {
      if (id !== mirror.id) return;
      if (res.ok && res.data) table = res.data;
      else error = res.error ?? "";
    });
  });

  const about = $derived(TABLES()[name] ?? { title: name, about: "", head: [] });
  const head = $derived(about.head.length ? about.head : (table?.head ?? []));
  const compares = $derived(name === "sums" || name === "safety");
  const rows = $derived(table ? sinceBase(table) : []);
  const different = $derived(rows.filter((r) => r.state !== "same").length);
  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const shown = $derived(
    rows.filter((r) => {
      if (changed && r.state === "same") return false;
      const all = r.row.join("\n").toLowerCase();
      return words.every((w) => all.includes(w));
    }),
  );
  const MOST = 1500;
  const STATES: Record<State, string> = $derived({ same: t("bez zmian"), changed: t("zmieniony"), added: t("nowy"), removed: t("usunięty") });
  const time = (text: string) => new Date(text).toLocaleString(localeTag());

  /** The block that a cell names, if it is one of the import. */
  function blockOf(row: string[], column: number) {
    if (column > (name === "references" ? 2 : 0)) return undefined;
    const plain = (row[column] ?? "").replace(/ \[[A-Z]+\d+\]$/, "").replaceAll('"', "").toLowerCase();
    return mirror.byName.get(plain) ?? mirror.byName.get(plain.split(".")[0]!);
  }
  function go(row: string[], column: number) {
    const item = blockOf(row, column);
    if (!item) return;
    const network = name === "references" && column === 2 ? networkOf(row[3] ?? "") : 0;
    mirror.openPlace({ item: item.id, network });
  }

  async function save() {
    const extra = table?.base ? [t("Od odbioru"), t("Wartość przy odbiorze")] : [];
    const content = shown.map((r) => [...r.row.map((t, i) => cell(name, i, t)), ...(table?.base ? [STATES[r.state], r.was] : [])]);
    const res = await api.saveWorkbook(`${mirror.index?.name ?? "Projekt"} ${about.title}`, [{ name: about.title, rows: [[...head, ...extra], ...content] }]);
    if (!res.ok) plc.problem = t("Nie zapisano: {0}", res.error);
    else if (res.data) plc.message = t("Zapisano: {0}", res.data);
  }

  async function accept() {
    const res = await api.tiaMirrorBase(mirror.id, name);
    if (res.ok && res.data) mirror.replace(res.data.id, res.data.mirror);
    else plc.problem = t("Nie zapamiętano: {0}", res.error);
  }
</script>

<div class="stay" bind:clientHeight={bar}>
  <div class="tia-page-header">
    <div>
      <h1>{about.title}</h1>
      <p>
        {about.about}
        {#if table}
          {t("Stan z {0}, wierszy: {1}.", time(table.madeAt), table.rows.length)}
          {#if name === "online"}{t("Identycznych obiektów: {0}.", table.note ?? 0)}{/if}
          {#if table.base}<b class:good={!different}>{t("Od odbioru {0}: {1}.", time(table.base.madeAt), different ? t("{0} różnic", different) : t("nic się nie zmieniło"))}</b>{/if}
        {/if}
      </p>
    </div>
    <div class="tia-actions">
      {#if table?.base}<label><input type="checkbox" bind:checked={changed} /> {t("tylko różnice")}</label>{/if}
      <input type="search" placeholder={t("Filtruj…")} aria-label={t("Filtruj tabelę")} bind:value={search} />
      {#if compares && table}
        <Button title={t("Następne odczyty będą porównywane z tym stanem")} onclick={accept}><Icon name="check" size={16} /> {table.base ? t("Ustaw odbiór od nowa") : t("Ustaw jako odbiór")}</Button>
      {/if}
      <Button kind="primary" disabled={!shown.length} onclick={save}><Icon name="download" size={16} /> {t("Zapisz do Excela…")}</Button>
    </div>
  </div>
</div>
<div class="tia-table-wrap" style:--head-top="{bar}px">
  {#if error}<p>{error}</p>{:else if !table}<p>{t("Wczytywanie…")}</p>
  {:else if !table.rows.length}<p>{name === "online" ? t("Program w sterowniku jest taki sam jak w projekcie.") : t("TIA Portal niczego tu nie zwróciło.")}</p>
  {:else}
    <table class="tia-table">
      <thead><tr>{#each head as h, i (i)}<th>{h}</th>{/each}{#if table.base}<th>{t("Od odbioru")}</th>{/if}</tr></thead>
      <tbody>
        {#each shown.slice(0, MOST) as r, n (n)}
          <tr class={r.state}>
            {#each head as _, i (i)}
              <td>{#if blockOf(r.row, i)}<button type="button" class="link" onclick={() => go(r.row, i)}>{cell(name, i, r.row[i] ?? "")}</button>{:else}{cell(name, i, r.row[i] ?? "")}{/if}</td>
            {/each}
            {#if table.base}<td>{STATES[r.state]}{r.state === "changed" ? t(", było {0}", r.was) : ""}</td>{/if}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if shown.length > MOST}<p>{t("Widać pierwsze {0} z {1}. Zawęź listę filtrem; do Excela trafią wszystkie.", MOST, shown.length)}</p>{/if}
  {/if}
</div>

<style>
  .stay {
    position: sticky;
    top: 0;
    z-index: 3;
  }
  .tia-actions label {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
  }
  input[type="search"] {
    width: 180px;
  }
  b {
    color: var(--red-text);
  }
  b.good {
    color: var(--green-text);
  }
  td {
    overflow-wrap: anywhere;
  }
  .changed td,
  .added td,
  .removed td {
    background: var(--amber-soft);
  }
  .removed td {
    text-decoration: line-through;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
</style>
