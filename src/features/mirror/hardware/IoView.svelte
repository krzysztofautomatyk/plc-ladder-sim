<script lang="ts">
  /** All inputs and outputs with their modules, for the screen and for Excel. */
  import Button from "../../../shared/components/Button.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { api } from "../../../shared/ipc/api";
  import { plc } from "../../../shared/stores/plc.svelte";
  import { moduleName, rangeOf } from "./io";
  import { s7 } from "../../sim7/s7.svelte";
  import SimValue from "../../sim7/SimValue.svelte";
  import { mirror } from "../mirror.svelte";

  let search = $state("");
  let bar = $state(0);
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
  const sim = $derived(s7.on);
  $effect(() => {
    if (sim) return s7.want(shown.slice(0, MOST).map((r) => `"${r.tag}"`));
  });

  async function save() {
    const head = ["Tag", t("Typ"), t("Adres"), t("Urządzenie"), "Slot", t("Moduł"), t("Numer katalogowy"), t("Zakres modułu"), t("Kanał"), t("Komentarz")];
    const table = shown.map((r) => [
      r.tag,
      r.type,
      r.address,
      r.module?.device ?? "",
      r.module ? String(r.module.slot) : "",
      r.module ? moduleName(r.module) : t("brak modułu"),
      r.module?.item.type.replace("OrderNumber:", "") ?? "",
      r.module ? rangeOf(r.module) : "",
      r.channel === null ? "" : String(r.channel),
      mirror.tr(r.comment),
    ]);
    const res = await api.saveWorkbook(`${mirror.index?.name ?? "Projekt"} lista IO`, [{ name: t("Lista IO"), rows: [head, ...table] }]);
    if (!res.ok) plc.problem = t("Nie zapisano listy: {0}", res.error);
    else if (res.data) plc.message = t("Lista I/O zapisana: {0}", res.data);
  }
</script>

<div class="stay" bind:clientHeight={bar}>
<div class="tia-page-header">
  <div>
    <h1>{t("Lista I/O")}</h1>
    <p>{t("{0} tagów wejść i wyjść{1}. Kliknij adres albo moduł, aby zobaczyć to wejście w stacji.", rows.length, lost ? t(", z czego {0} bez modułu", lost) : "")}</p>
  </div>
  <div class="tia-actions">
    <label><input type="checkbox" bind:checked={missing} /> {t("tylko bez modułu")}</label>
    <input type="search" placeholder={t("Filtruj…")} aria-label={t("Filtruj listę")} bind:value={search} />
    <Button kind="primary" disabled={!shown.length} onclick={save}><Icon name="download" size={16} /> {t("Zapisz do Excela…")}</Button>
  </div>
</div>
</div>
<div class="tia-table-wrap" style:--head-top="{bar}px">
  <table class="tia-table">
    <thead><tr><th>{t("Tag")}</th><th>{t("Typ")}</th><th>{t("Adres")}</th>{#if sim}<th>{t("Wartość teraz")}</th>{/if}<th>{t("Urządzenie")}</th><th>{t("Slot")}</th><th>{t("Moduł")}</th><th>{t("Zakres modułu")}</th><th>{t("Kanał")}</th><th>{t("Komentarz")}</th></tr></thead>
    <tbody>
      {#each shown.slice(0, MOST) as r, i (i)}
        <tr class:lost={!r.module} class:next={i > 0 && r.module?.item !== shown[i - 1]?.module?.item}>
          <td><button type="button" onclick={() => mirror.openTag(r.tag, r.item)}>{r.tag}</button></td>
          <td>{r.type}</td>
          <td><button type="button" class="address" disabled={!r.module} onclick={() => mirror.openModule(r.address)}>{r.address}</button></td>
          {#if sim}<td><SimValue name={`"${r.tag}"`} /></td>{/if}
          <td>{#if r.module}{@const name = r.module.device}<button type="button" class="link" title={t("Otwórz urządzenie")} onclick={() => mirror.openDevice(name)}>{name}</button>{/if}</td>
          <td>{r.module?.slot ?? ""}</td>
          <td>{#if r.module}<button type="button" class="link" title={t("Pokaż to wejście w module")} onclick={() => mirror.openModule(r.address)}>{moduleName(r.module)}</button>{:else}{t("brak modułu")}{/if}</td>
          <td class="range">{r.module ? rangeOf(r.module) : ""}</td>
          <td><b>{r.channel ?? ""}</b></td>
          <td>{mirror.tr(r.comment)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if shown.length > MOST}<p>{t("Widać pierwsze {0} z {1}. Do Excela trafią wszystkie.", MOST, shown.length)}</p>{/if}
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
  .stay {
    position: sticky;
    top: 0;
    z-index: 3;
  }
  .link {
    color: var(--accent-text);
  }
  .range {
    font-family: var(--font-mono);
    white-space: nowrap;
    color: var(--text-muted);
  }
  /* Another module begins here. */
  .next td {
    border-top: 2px solid var(--border-strong);
  }
  .address {
    font-family: var(--font-mono);
    color: var(--accent-text);
  }
  /* Without a module there is nothing to open, but the address is still to be read. */
  .address:disabled {
    opacity: 1;
    color: inherit;
    cursor: default;
  }
  .lost td {
    color: var(--amber-text);
  }
</style>
