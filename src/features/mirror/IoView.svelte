<script lang="ts">
  /** All inputs and outputs with their modules, for the screen and for Excel. */
  import Icon from "../../shared/components/Icon.svelte";
  import { api } from "../../shared/lib/api";
  import { plc } from "../../shared/stores/plc.svelte";
  import { moduleName } from "./io";
  import { mirror } from "./mirror.svelte";

  let search = $state("");
  let missing = $state(false);
  const rows = $derived(mirror.io);
  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const shown = $derived(
    rows.filter((r) => {
      if (missing && r.module) return false;
      const all = `${r.tag} ${r.address} ${r.module?.device ?? ""} ${r.module ? moduleName(r.module) : ""} ${mirror.tr(r.comment)}`.toLowerCase();
      return words.every((w) => all.includes(w));
    }),
  );
  const lost = $derived(rows.filter((r) => !r.module).length);
  const MOST = 1500;

  async function save() {
    const head = ["Tag", "Typ", "Adres", "Urządzenie", "Slot", "Moduł", "Numer katalogowy", "Kanał", "Komentarz"];
    const table = shown.map((r) => [
      r.tag,
      r.type,
      r.address,
      r.module?.device ?? "",
      r.module ? String(r.module.slot) : "",
      r.module ? moduleName(r.module) : "brak modułu",
      r.module?.item.type.replace("OrderNumber:", "") ?? "",
      r.channel === null ? "" : String(r.channel),
      mirror.tr(r.comment),
    ]);
    const res = await api.saveWorkbook(`${mirror.index?.name ?? "Projekt"} lista IO`, [{ name: "Lista IO", rows: [head, ...table] }]);
    if (!res.ok) plc.message = `Nie zapisano listy: ${res.error}`;
    else if (res.data) plc.message = `Lista I/O zapisana: ${res.data}`;
  }
</script>

<div class="tia-page-header">
  <div>
    <h1>Lista I/O</h1>
    <p>{rows.length} tagów wejść i wyjść{lost ? `, z czego ${lost} bez modułu` : ""}. Kliknij adres, aby zobaczyć moduł.</p>
  </div>
  <div class="tia-actions">
    <label><input type="checkbox" bind:checked={missing} /> tylko bez modułu</label>
    <input type="search" placeholder="Filtruj…" aria-label="Filtruj listę" bind:value={search} />
    <button type="button" class="tia-btn tia-btn-primary" disabled={!shown.length} onclick={save}><Icon name="download" size={13} /> Zapisz do Excela…</button>
  </div>
</div>
<div class="tia-table-wrap">
  <table class="tia-table">
    <thead><tr><th>Tag</th><th>Typ</th><th>Adres</th><th>Urządzenie</th><th>Slot</th><th>Moduł</th><th>Kanał</th><th>Komentarz</th></tr></thead>
    <tbody>
      {#each shown.slice(0, MOST) as r, i (i)}
        <tr class:lost={!r.module}>
          <td><button type="button" onclick={() => mirror.openTag(r.tag, r.item)}>{r.tag}</button></td>
          <td>{r.type}</td>
          <td><button type="button" class="address" disabled={!r.module} onclick={() => mirror.openModule(r.address)}>{r.address}</button></td>
          <td>{r.module?.device ?? ""}</td>
          <td>{r.module?.slot ?? ""}</td>
          <td>{r.module ? moduleName(r.module) : "brak modułu"}</td>
          <td>{r.channel ?? ""}</td>
          <td>{mirror.tr(r.comment)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if shown.length > MOST}<p>Widać pierwsze {MOST} z {shown.length}. Do Excela trafią wszystkie.</p>{/if}
</div>

<style>
  .tia-actions label {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
  }
  .tia-actions input[type="search"] {
    width: 180px;
  }
  td button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  td button:hover:not(:disabled) {
    text-decoration: underline;
  }
  .address {
    font-family: var(--font-mono);
    color: var(--accent-text);
  }
  .lost td {
    color: var(--amber-text);
  }
</style>
