<script lang="ts">
  /** The plant in tables: drives, tracks with what stands along them, carriers and links. The text is still there for the rest. */
  import Button from "../../shared/components/Button.svelte";
  import Tabs from "../../shared/components/Tabs.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { untrack } from "svelte";
  import { parsePlan, type PlantPlan } from "./plant";
  import { faultsOf, freshRow, LISTS, PARTS, renamed, withCell, type Column, type ListKey, type PartKey, type Row } from "./planForm";
  import PlanTable from "./PlanTable.svelte";

  let { plan, onapply, oncancel }: { plan: PlantPlan; onapply: (text: string) => void; oncancel: () => void } = $props();
  // One editor for one plan: the draft belongs to the person who writes.
  let draft = $state.raw(untrack(() => structuredClone($state.snapshot(plan)) as PlantPlan));
  let tab = $state<ListKey | "json">("tracks");
  let track = $state(0);
  let json = $state("");
  let wrong = $state("");

  const drives = $derived((draft.drives ?? []).map((d) => d.name));
  const tracks = $derived((draft.tracks ?? []).map((one) => one.name));
  const faults = $derived(faultsOf(draft));
  const list = $derived(LISTS().find((l) => l.key === tab));
  const rowsOf = (key: ListKey) => (draft[key] ?? []) as unknown as Row[];
  const put = (key: ListKey, rows: Row[]) => (draft = { ...draft, [key]: rows } as unknown as PlantPlan);

  function cell(key: ListKey, at: number, column: Column, value: unknown) {
    const old = rowsOf(key)[at]?.[column.key];
    put(key, withCell(rowsOf(key), at, column, value));
    if (column.key === "name" && (key === "drives" || key === "tracks")) draft = renamed(draft, key, String(old ?? ""), String(value));
  }
  const open = $derived(draft.tracks?.[track]);
  const partsOf = (key: PartKey) => (open?.[key] ?? []) as unknown as Row[];
  const putParts = (key: PartKey, rows: Row[]) => put("tracks", rowsOf("tracks").map((one, i) => (i === track ? { ...one, [key]: rows } : one)));

  function choose(next: ListKey | "json") {
    if (tab === "json" && next !== "json") {
      const found = parsePlan(json);
      if ("error" in found) return void (wrong = found.error);
      draft = found.plan;
    }
    if (next === "json") json = JSON.stringify(draft, null, 2);
    wrong = "";
    tab = next;
  }
  const apply = () => onapply(tab === "json" ? json : JSON.stringify(draft));
</script>

<section>
  <p class="head">
    <label>{t("Nazwa")} <input type="text" value={draft.name} onchange={(e) => (draft = { ...draft, name: e.currentTarget.value })} /></label>
    <label>{t("Odstęp wózków [m]")} <input type="number" step="any" min="0" value={draft.spacing} onchange={(e) => (draft = { ...draft, spacing: e.currentTarget.valueAsNumber || 0 })} /></label>
  </p>
  <Tabs
    tabs={[...LISTS().map((l) => ({ id: l.key as ListKey | "json", label: `${l.title} (${rowsOf(l.key).length})` })), { id: "json" as const, label: t("JSON") }]}
    value={tab}
    label={t("Opis instalacji")}
    onselect={choose}
  />
  {#if list}
    <p class="about">{list.about}</p>
    {#key list.key}
      <PlanTable
        title={list.title}
        columns={list.columns}
        rows={rowsOf(list.key)}
        {drives}
        {tracks}
        wrong={new Set(faults.filter((f) => f.list === list.key).map((f) => f.row))}
        chosen={list.key === "tracks" ? track : undefined}
        onchoose={(row) => list.key === "tracks" && (track = row)}
        oncell={(row, column, value) => cell(list.key, row, column, value)}
        onadd={() => put(list.key, [...rowsOf(list.key), freshRow(list.key, rowsOf(list.key), draft)])}
        onremove={(row) => put(list.key, rowsOf(list.key).filter((_, i) => i !== row))}
      />
    {/key}
    {#if list.key === "tracks" && open}
      {#each PARTS() as part (part.key)}
        <h3>{part.title}: {open.name}</h3>
        <PlanTable
          title="{part.title}: {open.name}"
          columns={part.columns}
          rows={partsOf(part.key)}
          {drives}
          {tracks}
          oncell={(row, column, value) => putParts(part.key, withCell(partsOf(part.key), row, column, value))}
          onadd={() => putParts(part.key, [...partsOf(part.key), freshRow(part.key, partsOf(part.key), draft)])}
          onremove={(row) => putParts(part.key, partsOf(part.key).filter((_, i) => i !== row))}
        />
      {/each}
    {/if}
  {:else}
    <textarea aria-label={t("Opis instalacji")} spellcheck="false" bind:value={json}></textarea>
  {/if}
  {#if faults.length && tab !== "json"}
    <ul class="wrong">{#each faults.slice(0, 8) as f, i (i)}<li>{LISTS().find((l) => l.key === f.list)!.title}, {f.row + 1}: {f.text}</li>{/each}</ul>
  {/if}
  {#if wrong}<p class="wrong" role="alert">{wrong}</p>{/if}
  <p>
    <Button kind="primary" onclick={apply}>{t("Zastosuj")}</Button>
    <Button onclick={oncancel}>{t("Anuluj")}</Button>
  </p>
</section>

<style>
  section {
    padding: 4px 16px 12px;
    font-size: 14px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 16px;
  }
  .head input[type="number"] {
    width: 90px;
  }
  .about {
    margin: 8px 0;
    color: var(--text-muted);
  }
  h3 {
    margin: 16px 0 6px;
    font-size: 14px;
  }
  textarea {
    width: 100%;
    height: 50vh;
    margin-top: 8px;
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .wrong {
    margin: 10px 0;
    color: var(--red-text);
  }
</style>
