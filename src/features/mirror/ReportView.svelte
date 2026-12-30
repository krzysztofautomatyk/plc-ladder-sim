<script lang="ts">
  /** What looks wrong in the imported program. A hint for a person, not a verdict. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { api } from "../../shared/ipc/api";
  import { plc } from "../../shared/stores/plc.svelte";
  import { labelOf, mirror } from "./mirror.svelte";
  import type { MirrorProblem } from "../../shared/types/mirror";

  let found = $state.raw<MirrorProblem[] | null>(null);
  let error = $state("");
  let tia = $state.raw<string[][]>([]);
  const placeOf = (name: string) => {
    const item = mirror.byName.get(name.toLowerCase());
    return item ? [{ item: item.id, network: 0 }] : [];
  };
  $effect(() => {
    if (!mirror.index?.tables?.some((t) => t.key === "unused")) return;
    void api.tiaMirrorTable(mirror.id, "unused").then((res) => (tia = res.data?.rows ?? []));
  });
  let open = $state<Record<string, boolean>>({ written_twice: true });
  $effect(() => {
    void api.tiaMirrorProblems(mirror.id).then((res) => {
      if (res.ok) found = res.data ?? [];
      else error = res.error ?? "";
    });
  });

  const KINDS: { key: string; title: string; about: string }[] = $derived([
    { key: "written_twice", title: t("Zmienne przypisywane w kilku miejscach"), about: t("Cewka „=” na tym samym bicie w kilku sieciach: wygrywa ostatnia w cyklu. S i R nie są liczone.") },
    { key: "no_module", title: t("Wejścia i wyjścia bez modułu"), about: t("Adres tagu nie należy do żadnego modułu w konfiguracji.") },
    { key: "unused_block", title: t("Bloki, których nic nie wywołuje"), about: t("FB i FC bez wywołania w programie.") },
    { key: "unused_db", title: t("Bloki danych, których nic nie używa"), about: t("Mogą być używane przez panel, OPC UA albo inny sterownik.") },
    { key: "unused_tia", title: t("Nieużywane według TIA Portal"), about: t("Z odsyłaczy, które TIA Portal zna sam. Odczytujesz je w „Narzędzia TIA”.") },
    { key: "unused_tag", title: t("Tagi, których nic nie używa"), about: t("Nie występują w programie ani na zaimportowanych panelach.") },
  ]);
  const all = $derived<MirrorProblem[]>([
    ...(found ?? []),
    ...tia.map((row) => ({ kind: "unused_tia", text: row[0] ?? "", more: `${row[1] ?? ""} ${row[2] ?? ""}`, places: placeOf(row[0] ?? "") })),
    ...mirror.io.filter((r) => !r.module).map((r) => ({ kind: "no_module", text: r.tag, more: r.address, places: [{ item: r.item, network: 0 }] })),
  ]);
  const groups = $derived(KINDS.filter((k) => k.key !== "unused_tia" || tia.length).map((k) => ({ ...k, list: all.filter((p) => p.kind === k.key) })));
  const where = (p: { item: number; network: number }) => {
    const item = mirror.items.get(p.item);
    return item ? `${labelOf(item)}${p.network ? t(", sieć {0}", p.network) : ""}` : "";
  };

  async function save() {
    const sheets = groups.map((g) => ({
      name: g.title.slice(0, 31),
      rows: [[t("Co"), t("Szczegóły"), t("Gdzie")], ...g.list.map((p) => [p.text, mirror.tr(p.more), p.places.map(where).join("; ")])],
    }));
    const res = await api.saveWorkbook(`${mirror.index?.name ?? "Projekt"} raport`, sheets);
    if (!res.ok) plc.problem = t("Nie zapisano raportu: {0}", res.error);
    else if (res.data) plc.message = t("Raport zapisany: {0}", res.data);
  }
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("Raport problemów")}</h1>
    <p>{t("To podpowiedzi do sprawdzenia, a nie błędy. Adresowania pośredniego (wskaźników) raport nie widzi.")}</p>
  </div>
  <div class="tia-actions">
    <Button kind="primary" disabled={!found} onclick={save}><Icon name="download" size={16} /> {t("Zapisz do Excela…")}</Button>
  </div>
</div>
<div class="list">
  {#if error}<p>{error}</p>{:else if !found}<p>{t("Sprawdzanie programu…")}</p>{/if}
  {#each found ? groups : [] as g (g.key)}
    <section>
      <button type="button" class="head" aria-expanded={!!open[g.key]} onclick={() => (open = { ...open, [g.key]: !open[g.key] })}>
        <span class:shut={!open[g.key]}><Icon name="chevron-down" size={12} /></span>
        <strong>{g.title}</strong>
        <b class:none={!g.list.length}>{g.list.length}</b>
        <small>{g.about}</small>
      </button>
      {#if open[g.key]}
        <ul>
          {#each g.list.slice(0, 400) as p, i (i)}
            <li>
              <code>{p.text}</code>
              {#if p.more}<span>{mirror.tr(p.more)}</span>{/if}
              {#each p.places as place, n (n)}<button type="button" onclick={() => mirror.openPlace(place, p.kind === "written_twice" ? p.text : "")}>{where(place)}</button>{/each}
            </li>
          {/each}
          {#if g.list.length > 400}<li>{t("… i {0} innych; wszystkie są w pliku Excela.", g.list.length - 400)}</li>{/if}
        </ul>
      {/if}
    </section>
  {/each}
</div>

<style>
  .list {
    padding: 14px 16px;
    display: grid;
    gap: 10px;
    font-size: 14px;
  }
  section {
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  .head {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 9px 12px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .head span {
    display: inline-flex;
  }
  .head small {
    color: var(--text-muted);
  }
  .shut {
    transform: rotate(-90deg);
  }
  b {
    padding: 1px 9px;
    border-radius: 999px;
    background: var(--amber-soft);
    color: var(--amber-text);
  }
  b.none {
    background: var(--green-soft);
    color: var(--green-text);
  }
  ul {
    margin: 0;
    padding: 0 12px 10px 34px;
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    padding: 4px 0;
    border-top: 1px solid var(--border-subtle);
  }
  li span {
    color: var(--text-muted);
  }
  li button {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    cursor: pointer;
  }
</style>
