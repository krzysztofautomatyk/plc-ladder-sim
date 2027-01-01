<script lang="ts">
  /** The signals that something waits for, and for each of them the way back to what sets it. */
  import { untrack } from "svelte";
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { api } from "../../shared/ipc/api";
  import { labelOf, mirror } from "../mirror/mirror.svelte";
  import { formats } from "../../shared/stores/formats.svelte";
  import { s7 } from "./s7.svelte";
  import { described, question } from "./signals";
  import Self from "./Trace.svelte";
  import type { S7Missing, S7Origin } from "../../shared/types/s7";

  interface Props {
    missing: S7Missing[];
    /** Signals above this one: a variable that holds itself would never end. */
    above?: string[];
    /** Gives a signal its value from the beginning. */
    onset?: (name: string, value: string) => void;
    /** Somebody looks at a signal: nothing is missing, only the way to it is asked for. */
    neutral?: boolean;
    /** Opens the way to the first signal at once. */
    unfold?: boolean;
    /** The place in the program was opened. */
    onleave?: () => void;
  }
  const { missing, above = [], onset, neutral = false, unfold = false, onleave }: Props = $props();

  const MOST = 12;
  const DEEP = 15;
  const HOW = $derived({ assign: t("ustawia, gdy"), set: t("włącza (S), gdy"), reset: t("kasuje (R), gdy"), value: t("wpisuje wartość"), text: t("wpisuje w tekście"), step: t("ustawia w kroku") });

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
    if (name in open) open = { ...open, [name]: res.ok && res.data ? res.data : (res.error ?? t("brak odpowiedzi")) };
  }

  $effect(() => {
    if (unfold && missing[0]) untrack(() => void toggle(missing[0]!.name));
  });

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

{#if choice}<p class="hint">{t("Przy sygnałach z „lub” wystarczy jeden z nich.")}</p>{/if}
<ul>
  {#each shown as m (`${m.name}|${m.wanted}`)}
    {@const origin = open[m.name]}
    {@const traceable = m.name.startsWith('"')}
    <li>
      {#if m.choice}<i>{t("lub")}</i>{/if}
      {#if neutral}{t("Teraz jest")} <b>{m.value}</b>{#if m.wanted}{t(". Kiedy miałby")} <b>{m.wanted}</b>?{/if}{:else}<code>{m.name}</code> {t("jest")} <b>{m.value}</b>{t(", ma być")} <b>{m.wanted}</b>{/if}
      {#if above.includes(m.name)}<small>{t("– ten sygnał jest już wyżej (podtrzymuje sam siebie)")}</small>
      {:else if traceable && above.length < DEEP}
        <Button aria-expanded={m.name in open} onclick={() => void toggle(m.name)}>{m.name in open ? t("Zwiń") : t("Co to ustawia?")}</Button>
      {/if}
      {#if m.name in open}
        <div class="origin">
          {#if origin === null || origin === undefined}<p>{t("Szukanie…")}</p>
          {:else if typeof origin === "string"}<p class="bad">{t("Nie udało się sprawdzić: {0}", origin)}</p>
          {:else}
            {#each described(s7.plan, m.name) as text (text)}<p>{t("W opisie linii: {0}.", text)}</p>{/each}
            {#each origin.writers as w, i (i)}
              {@const item = mirror.items.get(w.item)}
              {@const ask = question(w, m.wanted)}
              {@const said = ask ? s7.said.get(ask) : undefined}
              <section>
                <Button disabled={!item} title={t("Otwiera to miejsce w programie")} onclick={() => (mirror.openPlace({ item: w.item, network: w.network }, w.operand), onleave?.())}>{item ? labelOf(item) : t("blok {0}", w.item)}{w.network ? t(", sieć {0}", w.network) : ""}{w.how === "text" ? t(", linia {0}", w.line) : ""}</Button>
                <span>{HOW[w.how]}{w.how === "step" ? ` ${w.at}` : ""}{#if w.edge} <small>{t("(reaguje na zmianę sygnału)")}</small>{/if}</span>
                {#if w.condition}<code class="condition">{w.condition}</code>{:else if w.text}<code class="condition">{w.text}</code>{/if}
                {#if said && !said.error}
                  {#if said.holds}<p>{(w.how === "reset") === (m.wanted === "TRUE") ? t("To miejsce teraz nie przeszkadza.") : t("Ten warunek jest teraz spełniony. Skoro sygnał ma inną wartość, zmienia ją inne miejsce, wymuszenie albo ten blok nie jest wykonywany.")}</p>
                  {:else}<Self missing={said.missing} above={[...above, m.name]} {onset} {onleave} />{/if}
                {:else if w.needs.length}
                  <p>{t("Tego warunku nie da się policzyć tutaj. Zależy od:")}</p>
                  <ul>{#each w.needs as n (n)}<li><code>{n}</code>{#if s7.value(n)}{" = "}<b>{formats.show(s7.value(n)?.value ?? "", s7.value(n)?.type ?? "", n)}</b>{/if}{#if n.startsWith("#")}{" "}<small>{t("zmienna lokalna, wartość widać po otwarciu sieci")}</small>{/if}</li>{/each}</ul>
                {/if}
              </section>
            {:else}
              <p>
                {#if origin.closed}{t("Ustawia go blok „{0}”, którego kodu nie ma w imporcie. Jego wynik trzeba założyć.", origin.closed)}
                {:else if input(m.name)}{t("To wejście z instalacji ({0}). Program tylko je czyta.", mirror.tagOf(m.name)?.address)}
                {:else}{t("Nie znaleziono miejsca, które go ustawia. Może to robić HMI, inny sterownik albo wskaźnik.")}{/if}
              </p>
              {#if onset && ["TRUE", "FALSE"].includes(m.wanted) && !s7.plan?.initial?.some((x) => x.to === m.name)}
                <Button title={t("Dopisuje sygnał do „Muszą być od początku” jako założenie i ustawia go teraz")} onclick={() => onset(m.name, m.wanted)}>{t("Ustaw {0} od początku", m.wanted)}</Button>
              {/if}
            {/each}
          {/if}
        </div>
      {/if}
    </li>
  {/each}
</ul>
{#if missing.length > MOST}<Button onclick={() => (all = !all)}>{all ? t("Pokaż mniej") : t("Pokaż wszystkie ({0})", missing.length)}</Button>{/if}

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
    font-size: 12px;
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
    background: var(--bg-card);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
