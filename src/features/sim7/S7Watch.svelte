<script lang="ts">
  /** The variables of the S7 program in the Watch panel: values to change, to force and to slide. */
  import { untrack } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import ValueSlider from "../../shared/components/ValueSlider.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { paced } from "../../shared/lib/steps";
  import { plc } from "../../shared/stores/plc.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { s7 } from "./s7.svelte";
  import SimValue from "./SimValue.svelte";

  let wanted = $state("");
  $effect(() => {
    void plc.activeProjectId;
    untrack(() => s7.openList());
  });
  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (await s7.add(wanted)) wanted = "";
  }
  const chosen = $derived(mirror.selected && !mirror.selected.startsWith("#") && !s7.list.includes(mirror.selected) ? mirror.selected : "");

  const WHOLE = /^(S|US|U|D|UD)?Int$|^(Byte|Word)$/;
  /** Where the hand is, until the CPU says the same. */
  let held = $state<Record<string, number>>({});
  const slides = new Map<string, ReturnType<typeof paced>>();
  function slide(name: string, n: number, done: boolean) {
    held = { ...held, [name]: n };
    let one = slides.get(name);
    if (!one) slides.set(name, (one = paced((value) => s7.write(name, String(value)))));
    one.push(n);
    if (!done) return;
    one.flush();
    setTimeout(() => {
      const { [name]: _, ...rest } = held;
      held = rest;
    }, 600);
  }
  /** `16#1F` and the like count as numbers too. */
  const numberOf = (value: string) => Number(value.replace(/^16#/, "0x").replace(/^2#/, "0b").replaceAll("_", "")) || 0;
  function range(name: string, at: 0 | 1, text: string) {
    const n = Math.round(Number(text));
    const now = s7.sliders[name];
    if (!now || !Number.isFinite(n)) return;
    const next: [number, number] = at ? [now[0], n] : [n, now[1]];
    if (next[0] < next[1]) s7.setSlider(name, next);
  }
</script>

<section class="s7-watch" aria-label={t("Zmienne S7")}>
  <h3>{t("Zmienne S7")}</h3>
  <form onsubmit={add}>
    <input type="text" placeholder={t("\"DB\".zmienna, \"Tag\" albo %I0.0")} aria-label={t("Zmienna do obserwowania")} bind:value={wanted} />
    <Button type="submit" disabled={!wanted.trim()}><Icon name="plus" size={16} /> {t("Dodaj")}</Button>
  </form>
  {#if chosen}<Button onclick={() => void s7.add(chosen)}>{t("Dodaj zaznaczoną: {0}", chosen)}</Button>{/if}
  {#if s7.list.length}
    <ul>
      {#each s7.list as name (name)}
        {@const now = s7.on ? s7.value(name) : null}
        {@const slider = s7.sliders[name]}
        <li>
          <div class="line">
            <code title={name}>{name}</code>
            {#if now}<SimValue {name} />{:else}<small>{s7.on ? t("nieznana") : t("symulacja nie pracuje")}</small>{/if}
            {#if now && WHOLE.test(now.type)}<button type="button" class="small" aria-pressed={!!slider} title={t("Suwak i przyciski ±1, ±10, ±100")} onclick={() => s7.setSlider(name, slider ? null : [0, 100])}>{t("Suwak")}</button>{/if}
            <button type="button" class="small" aria-label={t("Usuń {0}", name)} title={t("Usuń z tabeli")} onclick={() => s7.remove(name)}>×</button>
          </div>
          {#if now && slider}
            <ValueSlider value={held[name] ?? numberOf(now.value)} min={slider[0]} max={slider[1]} label={t("Wartość {0}", name)} onchange={(n, done) => slide(name, n, done)} />
            <div class="range">
              <label>{t("Min")} <input type="number" value={slider[0]} onchange={(e) => range(name, 0, e.currentTarget.value)} /></label>
              <label>{t("Max")} <input type="number" value={slider[1]} onchange={(e) => range(name, 1, e.currentTarget.value)} /></label>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p>{t("Kliknij element w bloku i wybierz „Dodaj do Watch” albo wpisz nazwę zmiennej.")}</p>
  {/if}
</section>

<style>
  .s7-watch {
    display: grid;
    gap: 8px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border);
  }
  h3 {
    margin: 0;
    font-size: 14px;
  }
  form,
  .line,
  .range {
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }
  form input {
    flex: 1;
    min-width: 0;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    gap: 6px;
    padding: 6px 0;
    border-top: 1px solid var(--border-subtle);
  }
  code {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .small {
    min-width: 24px;
    height: 24px;
    padding: 0 6px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text-muted);
    font-size: 12px;
    cursor: pointer;
  }
  .small:hover,
  .small[aria-pressed="true"] {
    border-color: var(--accent);
    color: var(--text);
  }
  .range input {
    width: 80px;
  }
  .range,
  p,
  small {
    margin: 0;
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
