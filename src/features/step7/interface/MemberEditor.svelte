<script lang="ts">
  /** The interface of a block, the variables of a data block or the members of a data type, as a table to write in. */
  import { tick } from "svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import type { MirrorBody, MirrorMember } from "../../../shared/types/mirror";
  import { quoted } from "../../mirror/data/dbTree";
  import { mirror } from "../../mirror/mirror.svelte";
  import { drag, type Load } from "../desk/drag.svelte";
  import type { Session } from "../session/session.svelte";
  import { dropMember, editMember, freeName, insertMember, isOwned, isStruct, isType, moveMember, renameMember, rowsOf, stepMember, TYPES, type Row } from "./members";

  let { session, kind, name }: { session: Session; /** `FB`, `DB`, `UDT` and so on. */ kind: string; name: string } = $props();
  const body = $derived(session.body);
  let root = $state<HTMLTableElement>();
  let shut = $state.raw<ReadonlySet<string>>(new Set());
  const known = (n: string) => mirror.byName.has(n.toLowerCase());
  const types = $derived([...TYPES, ...[...mirror.byName.values()].filter((i) => i.kind === "type" || (kind === "FB" && i.class === "FB" && i.name !== name)).map((i) => `"${i.name}"`)]);
  const operand = (path: string[]) => (kind === "UDT" ? path.map(quoted).join(".") : `${kind === "DB" ? `"${name}".` : "#"}${path.map(quoted).join(".")}`);
  const keeps = (section: string) => section === "Static" && kind !== "UDT";

  const set = (next: MirrorBody, tag = "") => session.set(next, tag);
  const edit = (r: Row, more: Partial<MirrorMember>) => set(editMember(body, r.place, more), `m${r.place}.${Object.keys(more)[0]}`);
  const focus = async (place: string, field = "name") => {
    await tick();
    const el = root?.querySelector<HTMLInputElement>(`[data-place="${place}"] .${field}`);
    el?.focus();
    el?.select();
  };
  const listOf = (place: string): MirrorMember[] => {
    const [section, ...way] = place.split(".");
    let list = body.sections.find((s) => s.name === section)?.members ?? [];
    for (const i of way.slice(0, -1)) list = list[Number(i)]?.members ?? [];
    return list;
  };
  /** A new row at the end of a list, with the type of the one above it. */
  async function add(above: string, wanted: string, field = "type") {
    const list = listOf(`${above}.0`);
    const place = `${above}.${list.length}`;
    const last = list.at(-1);
    set(insertMember(body, place, { name: freeName(list, wanted.trim() || t("Zmienna")), type: last && !isStruct(last.type) && !isOwned(last) ? last.type : "Bool" }));
    await focus(place, field);
  }
  function called(r: Row, field: HTMLInputElement) {
    const now = field.value.trim();
    if (!now || now === r.member.name) return void (field.value = r.member.name);
    set(renameMember(body, r.place, now));
  }
  function typed(r: Row, field: HTMLInputElement) {
    const text = field.value.trim();
    // `int` is `Int`, and the name of a data type gets its quotes.
    const type = types.find((x) => x.toLowerCase() === text.toLowerCase() || x.toLowerCase() === `"${text.toLowerCase()}"`) ?? text;
    field.value = type;
    if (type !== r.member.type) edit(r, { type, ...(isStruct(type) ? { members: r.member.members ?? [], start: undefined } : { members: undefined }) });
  }
  const fold = (place: string) => {
    const next = new Set(shut);
    if (!next.delete(place)) next.add(place);
    shut = next;
  };

  function keys(e: KeyboardEvent, r: Row) {
    const field = (e.target as HTMLElement).classList[0] ?? "name";
    const way = r.place.split(".");
    const beside = (by: number) => [...way.slice(0, -1), Number(way.at(-1)) + by].join(".");
    if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      const by = e.key === "ArrowUp" ? -1 : 1;
      (e.target as HTMLElement).blur();
      const next = stepMember(session.body, r.place, by);
      if (next !== session.body) set(next);
      void focus(next === body ? r.place : beside(by), field);
    } else if (e.key === "Enter" || e.key === "ArrowDown" || e.key === "ArrowUp") {
      const rows = [...root!.querySelectorAll<HTMLInputElement>(`tr[data-place] .${field}, tr.add input`)];
      const at = rows.findIndex((x) => x.closest("tr")?.dataset.place === r.place);
      rows[at + (e.key === "ArrowUp" ? -1 : 1)]?.focus();
    } else if (e.key === "Insert") void (set(insertMember(body, r.place, { name: freeName(listOf(r.place), t("Zmienna")), type: r.member.type })), focus(r.place));
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  // -- order by hand; the same row can go into a network ---------------------------------
  let over = $state("");
  const row = (place: string) => ({
    over: (load: Load) => {
      const from = load.kind === "operand" ? load.member : undefined;
      if (!from || from === place || place.startsWith(`${from}.`)) return false;
      over = place;
      return true;
    },
    leave: () => (over = ""),
    drop: (load: Load) => void (load.kind === "operand" && load.member && set(moveMember(body, load.member, place))),
  });
</script>

{#snippet adding(above: string, depth: number)}
  <tr class="add" class:over={over === `${above}.${listOf(`${above}.0`).length}`} use:drag.take={row(`${above}.${listOf(`${above}.0`).length}`)}>
    <td colspan="6" style:padding-left="{30 + depth * 18}px">
      <input placeholder={t("<Dodaj nową>")} aria-label={t("Nowa zmienna w {0}", above.split(".")[0]!)} onkeydown={(e) => { const field = e.currentTarget; if ((e.key !== "Enter" && e.key !== "Tab") || !field.value.trim()) return; e.preventDefault(); const wanted = field.value; field.value = ""; void add(above, wanted); }} onblur={(e) => { const field = e.currentTarget; if (!field.value.trim()) return; const wanted = field.value; field.value = ""; const list = listOf(`${above}.0`); set(insertMember(body, `${above}.${list.length}`, { name: freeName(list, wanted.trim()), type: "Bool" })); }} />
    </td>
  </tr>
{/snippet}

<datalist id="types">{#each types as x (x)}<option value={x}></option>{/each}</datalist>
<table bind:this={root}>
  <thead><tr><th>{t("Name")}</th><th>{t("Data type")}</th><th>{kind === "DB" ? t("Start value") : t("Default value")}</th><th>{t("Retain")}</th><th>{t("Comment")}</th><th></th></tr></thead>
  <tbody>
    {#each body.sections as s (s.name)}
      {@const rows = rowsOf(s.name, s.members, shut)}
      {@const lone = body.sections.length === 1}
      {#if !lone}
        <tr class="section"><td colspan="6"><button type="button" aria-expanded={!shut.has(s.name)} onclick={() => fold(s.name)}><span class:shut={shut.has(s.name)}><Icon name="chevron-down" size={12} /></span> {s.name} <small>{s.members.length || ""}</small></button></td></tr>
      {/if}
      {#if !shut.has(s.name)}
        {#each rows as r, i (r.place)}
          {@const m = r.member}
          {@const owned = isOwned(m)}
          {@const inner = isStruct(m.type)}
          <tr data-place={r.place} class:over={over === r.place} class:owned use:drag.take={row(r.place)} onkeydown={(e) => keys(e, r)}>
            <td style:padding-left="{6 + r.depth * 18}px">
              <span class="first">
                <button type="button" class="grip" tabindex="-1" aria-label={t("Przeciągnij {0}", m.name)} title={t("Przeciągnij do sieci albo w inne miejsce tabeli (Alt+↑ ↓)")} onpointerdown={(e) => drag.press(e, { kind: "operand", text: operand(r.path), member: r.place }, operand(r.path))}>⋮⋮</button>
                {#if inner}<button type="button" class="grip" aria-label={t("Zwiń albo rozwiń {0}", m.name)} aria-expanded={!shut.has(r.place)} onclick={() => fold(r.place)}><span class:shut={shut.has(r.place)}><Icon name="chevron-down" size={12} /></span></button>{/if}
                <input class="name" class:wrong={r.twice} aria-label={t("Nazwa")} title={r.twice ? t("Ta nazwa jest tu dwa razy") : undefined} readonly={owned} value={m.name} onchange={(e) => called(r, e.currentTarget)} />
              </span>
            </td>
            <td><input class="type" class:wrong={!isType(m.type, known)} aria-label={t("Typ {0}", m.name)} title={isType(m.type, known) ? undefined : t("Nie ma takiego typu")} list="types" readonly={owned} value={m.type} onchange={(e) => typed(r, e.currentTarget)} /></td>
            <td>{#if !inner && !owned}<input class="start" aria-label={t("Wartość startowa {0}", m.name)} value={m.start ?? ""} oninput={(e) => edit(r, { start: e.currentTarget.value || undefined })} />{/if}</td>
            <td class="mid">{#if keeps(s.name) && !r.depth && !owned}<input type="checkbox" aria-label={t("Retain {0}", m.name)} checked={!!m.retain} onchange={(e) => edit(r, { retain: e.currentTarget.checked || undefined })} />{/if}</td>
            <td><input class="comment" aria-label={t("Komentarz {0}", m.name)} value={mirror.tr(m.comment)} oninput={(e) => edit(r, { comment: e.currentTarget.value || undefined })} /></td>
            <td>{#if !owned}<button type="button" class="drop" aria-label={t("Usuń {0}", m.name)} title={t("Usuń {0}", m.name)} onclick={() => set(dropMember(body, r.place))}><Icon name="trash" size={16} /></button>{/if}</td>
          </tr>
          <!-- Behind the last member of a structure comes the row for one more. -->
          {#if inner && !shut.has(r.place) && !m.members?.length}{@render adding(r.place, r.depth + 1)}{/if}
          {#each Array.from({ length: Math.max(0, r.depth - (rows[i + 1]?.depth ?? 0)) }, (_, k) => k) as up (up)}
            {@render adding(r.place.split(".").slice(0, -1 - up).join("."), r.depth - up)}
          {/each}
        {/each}
        {#if s.name !== "Return"}{@render adding(s.name, 0)}{/if}
      {/if}
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }
  th {
    padding: 4px 8px;
    background: var(--cds-layer-accent-01);
    color: var(--text-strong);
    font-weight: 600;
    text-align: left;
  }
  td {
    padding: 0 4px;
    border-bottom: 1px solid var(--border-subtle);
  }
  tr[data-place]:hover td {
    background: var(--bg-hover);
  }
  .over td {
    border-top: 2px solid var(--accent);
  }
  .first {
    display: flex;
    align-items: center;
  }
  input:not([type="checkbox"]) {
    width: 100%;
    height: 26px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text);
    font: inherit;
  }
  input:not([type="checkbox"]):hover:not([readonly]),
  input:not([type="checkbox"]):focus {
    border-color: var(--border-strong);
    background: var(--bg-card);
  }
  input.type,
  input.start {
    font-family: var(--font-mono);
  }
  input.wrong {
    color: var(--cds-text-error);
    text-decoration: underline dotted;
  }
  .owned input {
    color: var(--text-muted);
  }
  .mid {
    text-align: center;
  }
  .add input::placeholder {
    color: var(--text-faint);
  }
  .section td {
    background: var(--bg-card-2);
  }
  .section button {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 4px;
    font-weight: 600;
  }
  button {
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  small {
    color: var(--text-muted);
  }
  .grip {
    padding: 2px 4px;
    color: var(--text-faint);
    cursor: grab;
    touch-action: none;
  }
  .drop {
    display: grid;
    padding: 4px;
    color: var(--text-muted);
    opacity: 0;
  }
  tr:hover .drop,
  .drop:focus-visible {
    opacity: 1;
  }
  .shut {
    display: inline-flex;
    transform: rotate(-90deg);
  }
</style>
