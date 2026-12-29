<script lang="ts">
  /** The signals that something waits for, and for each of them the way back to what sets it. */
  import { api } from "../../shared/lib/api";
  import { labelOf, mirror } from "../mirror/mirror.svelte";
  import { s7 } from "./s7.svelte";
  import { described, question } from "./signals";
  import Self from "./Trace.svelte";
  import type { S7Missing, S7Origin } from "./types";

  interface Props {
    missing: S7Missing[];
    /** Signals above this one: a variable that holds itself would never end. */
    above?: string[];
    /** Gives a signal its value from the beginning. */
    onset?: (name: string, value: string) => void;
    /** Somebody looks at a signal: nothing is missing, only the way to it is asked for. */
    neutral?: boolean;
  }
  const { missing, above = [], onset, neutral = false }: Props = $props();

  const MOST = 12;
  const DEEP = 15;
  const HOW = { assign: "ustawia, gdy", set: "włącza (S), gdy", reset: "kasuje (R), gdy", value: "wpisuje wartość", text: "wpisuje w tekście", step: "ustawia w kroku" };

  let all = $state(false);
  let open = $state.raw<Record<string, S7Origin | string | null>>({});
  const shown = $derived(all ? missing : missing.slice(0, MOST));
  const choice = $derived(missing.some((m) => m.choice));

  async function toggle(name: string) {
    if (name in open) {
      const { [name]: _, ...rest } = open;
      open = rest;
      return;
    }
    open = { ...open, [name]: null };
    const res = await api.s7Origins(name);
    if (name in open) open = { ...open, [name]: res.ok && res.data ? res.data : (res.error ?? "brak odpowiedzi") };
  }

  // Only what is open is asked for.
  const wantedOf = $derived(new Map(missing.map((m) => [m.name, m.wanted])));
  const asked = $derived(
    Object.entries(open).flatMap(([name, o]) => (o && typeof o === "object" ? o.writers.map((w) => question(w, wantedOf.get(name) ?? "")) : [])).filter(Boolean),
  );
  const needed = $derived(Object.values(open).flatMap((o) => (o && typeof o === "object" ? o.writers.flatMap((w) => w.needs) : [])));
  $effect(() => s7.wantSaid(asked, true));
  $effect(() => s7.want(needed.filter((n) => n.startsWith('"'))));

  const input = (name: string) => /^%?[IE]/i.test(mirror.tagOf(name)?.address ?? "");
</script>

{#if choice}<p class="hint">Przy sygnałach z „lub” wystarczy jeden z nich.</p>{/if}
<ul>
  {#each shown as m (`${m.name}|${m.wanted}`)}
    {@const origin = open[m.name]}
    {@const traceable = m.name.startsWith('"')}
    <li>
      {#if m.choice}<i>lub</i>{/if}
      {#if neutral}Teraz jest <b>{m.value}</b>. Kiedy miałby <b>{m.wanted}</b>?{:else}<code>{m.name}</code> jest <b>{m.value}</b>, ma być <b>{m.wanted}</b>{/if}
      {#if above.includes(m.name)}<small>– ten sygnał jest już wyżej (podtrzymuje sam siebie)</small>
      {:else if traceable && above.length < DEEP}
        <button type="button" class="tia-btn" aria-expanded={m.name in open} onclick={() => void toggle(m.name)}>{m.name in open ? "Zwiń" : "Co to ustawia?"}</button>
      {/if}
      {#if m.name in open}
        <div class="origin">
          {#if origin === null || origin === undefined}<p>Szukanie…</p>
          {:else if typeof origin === "string"}<p class="bad">Nie udało się sprawdzić: {origin}</p>
          {:else}
            {#each described(s7.plan, m.name) as text (text)}<p>W opisie linii: {text}.</p>{/each}
            {#each origin.writers as w, i (i)}
              {@const item = mirror.items.get(w.item)}
              {@const ask = question(w, m.wanted)}
              {@const said = ask ? s7.said.get(ask) : undefined}
              <section>
                <button type="button" class="tia-btn" disabled={!item} title="Otwiera to miejsce w programie" onclick={() => mirror.openPlace({ item: w.item, network: w.network }, w.operand)}>{item ? labelOf(item) : `blok ${w.item}`}{w.network ? `, sieć ${w.network}` : ""}{w.how === "text" ? `, linia ${w.line}` : ""}</button>
                <span>{HOW[w.how]}{w.how === "step" ? ` ${w.at}` : ""}{#if w.edge} <small>(reaguje na zmianę sygnału)</small>{/if}</span>
                {#if w.condition}<code class="condition">{w.condition}</code>{:else if w.text}<code class="condition">{w.text}</code>{/if}
                {#if said && !said.error}
                  {#if said.holds}<p>{(w.how === "reset") === (m.wanted === "TRUE") ? "To miejsce teraz nie przeszkadza." : "Ten warunek jest teraz spełniony. Skoro sygnał ma inną wartość, zmienia ją inne miejsce, wymuszenie albo ten blok nie jest wykonywany."}</p>
                  {:else}<Self missing={said.missing} above={[...above, m.name]} {onset} />{/if}
                {:else if w.needs.length}
                  <p>Tego warunku nie da się policzyć tutaj. Zależy od:</p>
                  <ul>{#each w.needs as n (n)}<li><code>{n}</code>{#if s7.value(n)}{" = "}<b>{s7.value(n)?.value}</b>{/if}{#if n.startsWith("#")}{" "}<small>zmienna lokalna, wartość widać po otwarciu sieci</small>{/if}</li>{/each}</ul>
                {/if}
              </section>
            {:else}
              <p>
                {#if origin.closed}Ustawia go blok „{origin.closed}”, którego kodu nie ma w imporcie. Jego wynik trzeba założyć.
                {:else if input(m.name)}To wejście z instalacji ({mirror.tagOf(m.name)?.address}). Program tylko je czyta.
                {:else}Nie znaleziono miejsca, które go ustawia. Może to robić HMI, inny sterownik albo wskaźnik.{/if}
              </p>
              {#if onset && ["TRUE", "FALSE"].includes(m.wanted) && !s7.plan?.initial?.some((x) => x.to === m.name)}
                <button type="button" class="tia-btn" title="Dopisuje sygnał do „Muszą być od początku” jako założenie i ustawia go teraz" onclick={() => onset(m.name, m.wanted)}>Ustaw {m.wanted} od początku</button>
              {/if}
            {/each}
          {/if}
        </div>
      {/if}
    </li>
  {/each}
</ul>
{#if missing.length > MOST}<button type="button" class="tia-btn" onclick={() => (all = !all)}>{all ? "Pokaż mniej" : `Pokaż wszystkie (${missing.length})`}</button>{/if}

<style>
  ul {
    margin: 2px 0 4px;
    padding-left: 18px;
  }
  li {
    margin: 3px 0;
  }
  i {
    color: var(--text-muted);
  }
  p {
    margin: 4px 0;
  }
  .hint,
  small {
    color: var(--text-muted);
    font-size: 11.5px;
  }
  .bad {
    color: var(--red-text);
  }
  .origin {
    margin: 4px 0 8px;
    padding: 4px 10px;
    border-left: 2px solid var(--accent);
  }
  section {
    margin: 4px 0 8px;
  }
  .condition {
    display: block;
    max-height: 90px;
    overflow: auto;
    margin: 4px 0;
    padding: 4px 8px;
    border-radius: 4px;
    background: var(--bg-card);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
