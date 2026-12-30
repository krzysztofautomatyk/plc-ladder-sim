<script lang="ts">
  /** What changes when: each rule has a condition, a layer and what that looks like meanwhile. */
  import Button from "../../../shared/components/Button.svelte";
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { colorOf } from "../hmi";
  import type { Layer } from "../drawing/svg";
  import type { Look, Rule } from "../types";
  import VarInput from "./VarInput.svelte";

  interface Props {
    rules: Rule[];
    layers: Layer[];
    onchange: (rules: Rule[]) => void;
    drive?: boolean;
    /** Places like `{on}`, in the rules of a symbol. */
    params?: string[];
    /** The layer that is chosen beside the rules; a new rule is for it. */
    layer?: string;
  }
  let { rules, layers, onchange, drive = false, params, layer = "" }: Props = $props();

  const EFFECTS: [key: keyof Look, label: string, start: string | number | boolean][] = $derived([
    ["fill", t("Wypełnienie"), "#22a45d"],
    ["stroke", t("Kontur"), "#22a45d"],
    ["blink", t("Miga"), true],
    ["hide", t("Znika"), true],
    ["opacity", t("Krycie (0–1)"), 0.3],
    ["turn", t("Obrót (°)"), 45],
    ["dx", t("W prawo (px)"), 10],
    ["dy", t("W dół (px)"), 10],
    ["text", t("Tekst"), "ON"],
  ]);
  const labelOf = $derived(new Map(EFFECTS.map(([k, label]) => [k, label])));
  const effects = (r: Rule) => EFFECTS.map(([k]) => k).filter((k) => r[k] !== undefined && r[k] !== null && r[k] !== false);

  const put = (at: number, rule: Rule) => onchange(rules.map((r, i) => (i === at ? rule : r)));
  function drop(at: number, key: keyof Look) {
    const { [key]: _, ...rest } = rules[at]!;
    put(at, rest as Rule);
  }
  function swap(at: number, by: number) {
    const next = [...rules];
    [next[at], next[at + by]] = [next[at + by]!, next[at]!];
    onchange(next);
  }
  const add = () => onchange([...rules, { ...(layer ? { layer } : {}), when: params?.length ? `{${params[0]}}` : "", fill: "#22a45d" }]);
</script>

{#each rules as r, i (i)}
  <fieldset>
    <legend>{t("Reguła {0}", i + 1)}</legend>
    <div class="line">
      <span>{t("Gdy")}</span>
      <VarInput value={r.when} label={t("Warunek reguły {0}", i + 1)} {drive} onchange={(when) => put(i, { ...r, when })} />
    </div>
    {#if params?.length}
      <div class="line"><span></span>{#each params as p (p)}<button type="button" class="chip" onclick={() => put(i, { ...r, when: r.when.trim() ? `${r.when} AND {${p}}` : `{${p}}` })}>{`{${p}}`}</button>{/each}</div>
    {/if}
    <label class="line">
      <span>{t("warstwa")}</span>
      <select value={r.layer ?? ""} onchange={(e) => put(i, { ...r, layer: e.currentTarget.value })}>
        <option value="">{t("(cały element)")}</option>
        {#each layers as l, n (n)}<option value={l.id}>{"\u00a0".repeat(l.depth * 2)}{l.id}</option>{/each}
        {#if r.layer && !layers.some((l) => l.id === r.layer)}<option value={r.layer}>{t("{0} (nie ma jej w rysunku)", r.layer)}</option>{/if}
      </select>
    </label>
    {#each effects(r) as k (k)}
      <label class="line">
        <span>{labelOf.get(k)}</span>
        {#if k === "fill" || k === "stroke"}
          <input type="color" value={/^#[\da-f]{6}$/i.test(String(r[k])) ? r[k] : "#808080"} oninput={(e) => put(i, { ...r, [k]: e.currentTarget.value })} />
          <input type="text" class="short" aria-label={t("{0}: kolor", labelOf.get(k))} class:wrong={!colorOf(String(r[k]))} value={r[k]} onchange={(e) => put(i, { ...r, [k]: e.currentTarget.value.trim() })} />
        {:else if k === "text"}<input type="text" value={r.text} onchange={(e) => put(i, { ...r, text: e.currentTarget.value })} />
        {:else if k === "blink" || k === "hide"}<em>{t("tak")}</em>
        {:else}<input type="number" class="short" step={k === "opacity" ? 0.1 : 1} value={r[k]} onchange={(e) => Number.isFinite(e.currentTarget.valueAsNumber) && put(i, { ...r, [k]: e.currentTarget.valueAsNumber })} />{/if}
        <button type="button" class="x" aria-label={t("Usuń: {0}", labelOf.get(k))} onclick={() => drop(i, k)}>×</button>
      </label>
    {/each}
    <div class="foot">
      <select
        aria-label={t("Dodaj zmianę wyglądu")}
        value=""
        onchange={(e) => {
          const found = EFFECTS.find(([k]) => k === e.currentTarget.value);
          e.currentTarget.value = "";
          if (found) put(i, { ...r, [found[0]]: found[2] });
        }}
      >
        <option value="">{t("+ zmiana wyglądu…")}</option>
        {#each EFFECTS.filter(([k]) => !effects(r).includes(k)) as [k, label] (k)}<option value={k}>{label}</option>{/each}
      </select>
      <button type="button" class="x" title={t("Wcześniej")} aria-label={t("Przesuń wyżej")} disabled={!i} onclick={() => swap(i, -1)}><Icon name="arrow-up" size={12} /></button>
      <button type="button" class="x" title={t("Później: wygrywa z wcześniejszymi")} aria-label={t("Przesuń niżej")} disabled={i === rules.length - 1} onclick={() => swap(i, 1)}><Icon name="arrow-down" size={12} /></button>
      <button type="button" class="x" title={t("Usuń regułę")} aria-label={t("Usuń regułę {0}", i + 1)} onclick={() => onchange(rules.filter((_, n) => n !== i))}><Icon name="trash" size={12} /></button>
    </div>
  </fieldset>
{/each}
<Button disabled={rules.length >= 40} onclick={add}><Icon name="plus" size={12} /> {t("Dodaj regułę{0}", layer ? t(" dla „{0}”", layer) : "")}</Button>
{#if rules.length > 1}<p>{t("Gdy pasuje kilka reguł, wygrywa ostatnia.")}</p>{/if}

<style>
  fieldset {
    display: grid;
    gap: 5px;
    margin: 0 0 8px;
    padding: 6px 8px 8px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  legend {
    padding: 0 4px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .line {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .line > span:first-child {
    flex: 0 0 72px;
    color: var(--text-muted);
  }
  .line select,
  .line input[type="text"] {
    flex: 1;
    min-width: 0;
  }
  input[type="color"] {
    width: 32px;
    padding: 1px;
  }
  .short {
    width: 80px;
  }
  .wrong {
    border-color: var(--red);
  }
  em {
    flex: 1;
    font-style: normal;
  }
  .foot {
    display: flex;
    gap: 4px;
  }
  .foot select {
    flex: 1;
  }
  .x {
    padding: 2px 5px;
    border: 0;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .chip {
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg-card-2);
    font-family: var(--font-mono);
    font-size: 12px;
    cursor: pointer;
  }
  p {
    margin: 6px 0 0;
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
