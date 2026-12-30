<script lang="ts">
  /** The actions of a step: interlock, event, qualifier and what is done. Enter makes the next row. */
  import { tick } from "svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import NameField from "../desk/NameField.svelte";
  import type { Offer, Scope } from "../model/operands";
  import { EVENTS, headOf, headText, KINDS, type Head } from "./actions";

  let { actions, steps, scope, change }: { actions: [string, string][]; steps: string[]; scope: () => Scope; change: (actions: [string, string][], kind?: string) => void } = $props();
  let fields: (HTMLInputElement | undefined)[] = [];
  const others = $derived<Offer[]>([...steps, "S_ALL"].map((text) => ({ text, type: t("krok"), note: "" })));

  const write = (at: number, text: string) => change(actions.map((a, i) => (i === at ? [a[0], text] : a)), `action${at}`);
  const head = (at: number, more: Partial<Head>) => change(actions.map((a, i) => (i === at ? [headText({ ...headOf(a[0]), ...more }), a[1]] : a)));
  async function add(behind = actions.length - 1) {
    // The next action is often of the same kind.
    change(actions.toSpliced(behind + 1, 0, [actions[behind]?.[0] ?? "N", ""]));
    await tick();
    fields[behind + 1]?.focus();
  }
  async function move(at: number, by: 1 | -1) {
    if (at + by < 0 || at + by >= actions.length) return;
    change(actions.toSpliced(at, 1).toSpliced(at + by, 0, actions[at]!));
    await tick();
    fields[at + by]?.focus();
  }
  async function drop(at: number) {
    change(actions.toSpliced(at, 1));
    await tick();
    fields[Math.max(0, at - 1)]?.focus();
  }
  function keys(e: KeyboardEvent, at: number): boolean {
    if (e.key === "Enter") void add(at);
    else if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) void move(at, e.key === "ArrowUp" ? -1 : 1);
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") fields[at + (e.key === "ArrowUp" ? -1 : 1)]?.focus();
    else if (e.key === "Backspace" && !actions[at]![1]) void drop(at);
    else return false;
    return true;
  }
</script>

<table>
  <thead><tr><th class="lock" title={t("Tylko gdy warunek blokady (Interlock) jest spełniony")}>-(C)-</th><th>{t("Zdarzenie")}</th><th>{t("Co")}</th><th>{t("Akcja")}</th><th></th></tr></thead>
  <tbody>
    {#each actions as [first, text], i (i)}
      {@const h = headOf(first)}
      {@const kind = KINDS()[h.kind]}
      <tr>
        <td><input type="checkbox" aria-label={t("Z blokadą")} checked={h.interlock} onchange={(e) => head(i, { interlock: e.currentTarget.checked })} /></td>
        <td>
          <select aria-label={t("Zdarzenie")} title={EVENTS().find(([e]) => e === h.event)?.[1] ?? ""} value={h.event} onchange={(e) => head(i, { event: e.currentTarget.value })}>
            {#each EVENTS() as [e, about] (e)}<option value={e}>{e || "–"} {about}</option>{/each}
          </select>
        </td>
        <td>
          <select aria-label={t("Kwalifikator")} title={kind?.about ?? ""} value={h.kind} onchange={(e) => { const next = KINDS()[e.currentTarget.value]!; head(i, { kind: e.currentTarget.value, ...(next.event === "must" && !h.event ? { event: "S1" } : next.event === "never" ? { event: "" } : {}) }); }}>
            {#if !kind}<option value={h.kind}>{h.kind}</option>{/if}
            {#each Object.entries(KINDS()) as [k, { about }] (k)}<option value={k}>{k} {about}</option>{/each}
          </select>
        </td>
        <td class="wide"><NameField value={text} label={t("Akcja {0}", i + 1)} hint={kind?.hint} {scope} more={/^O(N|FF)$/.test(h.kind) ? others : []} change={(now) => write(i, now)} keys={(e) => keys(e, i)} take={(el) => (fields[i] = el)} /></td>
        <td><button type="button" aria-label={t("Usuń akcję")} title={t("Usuń akcję")} onclick={() => void drop(i)}><Icon name="trash" size={16} /></button></td>
      </tr>
    {/each}
    <tr><td colspan="5"><button type="button" class="new" onclick={() => void add()}>{t("<Dodaj akcję>")}</button></td></tr>
  </tbody>
</table>

<style>
  .lock {
    white-space: nowrap;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }
  th {
    padding: 3px 6px;
    background: var(--bg-card-2);
    font-weight: 600;
    text-align: left;
  }
  td {
    padding: 1px 3px;
    border-top: 1px solid var(--border-subtle);
  }
  .wide {
    width: 100%;
  }
  select {
    /* As wide as the short name; the list shows the rest. */
    width: 6.5em;
  }
  button {
    display: grid;
    place-items: center;
    padding: 4px;
    border: 0;
    background: none;
    color: var(--text-muted);
    font: inherit;
    cursor: pointer;
  }
  button:hover {
    color: var(--text-strong);
  }
  .new {
    padding: 4px 6px;
  }
</style>
