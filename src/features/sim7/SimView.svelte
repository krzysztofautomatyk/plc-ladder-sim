<script lang="ts">
  /** The simulated CPU: watch list, events, forced variables and what it leaves out. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import Curve from "./Curve.svelte";
  import { s7 } from "./s7.svelte";
  import SimValue from "./SimValue.svelte";
  import type { S7Note } from "../../shared/types/s7";
  import { eventText, NOTES } from "./words";

  let wanted = $state("");
  const s = $derived(s7.on ? s7.status : null);
  const kinds = $derived(
    NOTES().map(([kind, title, about]) => {
      const found = new Map<string, S7Note[]>();
      for (const n of s7.notes.filter((n) => n.kind === kind)) found.set(n.text, [...(found.get(n.text) ?? []), n]);
      return { kind, title, about, found: [...found] };
    }).filter((k) => k.found.length),
  );
  const nameOf = (id: number) => mirror.items.get(id)?.name ?? "";
  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (await s7.add(wanted)) wanted = "";
  }
  const seconds = (ms: number) => `${(ms / 1000).toFixed(2)} s`;
</script>

<div class="tia-page-header">
  <div>
    <h1>{t("Symulacja")}</h1>
    <p>{t("Program z importu wykonywany w aplikacji. Do nauki i prób: nie zastępuje testu na sterowniku, a tym bardziej odbioru Safety.")}</p>
  </div>
  {#if s}
    <div class="tia-actions">
      <Button onclick={() => void s7.control("save")}><Icon name="save" size={16} /> {t("Zapamiętaj stan")}</Button>
      <Button disabled={!s.saved} onclick={() => void s7.control("restore")}><Icon name="undo" size={16} /> {t("Wróć do zapamiętanego")}</Button>
      <Button title={t("Zmienne retentywne i wejścia zostają")} onclick={() => void s7.control("warm")}>{t("Restart ciepły")}</Button>
    </div>
  {/if}
</div>

{#if !s}
  <p class="none">{t("Kliknij „Symuluj program” na pasku powyżej.")}</p>
{:else}
  <section>
    <h2>{t("Obserwowane zmienne")}</h2>
    <form onsubmit={add}>
      <input type="text" placeholder={t("\"DB\".zmienna, \"Tag\" albo %I0.0")} aria-label={t("Zmienna do obserwowania")} bind:value={wanted} />
      <Button type="submit" disabled={!wanted.trim()}><Icon name="plus" size={16} /> {t("Dodaj")}</Button>
      {#if mirror.selected && !mirror.selected.startsWith("#") && !s7.list.includes(mirror.selected)}
        <Button onclick={() => void s7.add(mirror.selected)}>{t("Dodaj zaznaczoną: {0}", mirror.selected)}</Button>
      {/if}
    </form>
    {#if s7.list.length}
      <table class="tia-table">
        <thead><tr><th>{t("Zmienna")}</th><th>{t("Typ")}</th><th>{t("Wartość")}</th><th>{t("Ostatnia minuta")}</th><th></th></tr></thead>
        <tbody>
          {#each s7.list as name (name)}
            <tr>
              <td><code>{name}</code></td>
              <td>{s7.value(name)?.type ?? t("nieznana")}</td>
              <td><SimValue {name} /></td>
              <td><Curve points={s7.curves[name] ?? []} /></td>
              <td><Button aria-label={t("Usuń {0}", name)} onclick={() => s7.remove(name)}>×</Button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  {#if s.forces.length}
    <section>
      <h2>{t("Wymuszone")} <Button onclick={() => void s7.releaseAll()}>{t("Zwolnij wszystkie")}</Button></h2>
      <table class="tia-table">
        <tbody>
          {#each s.forces as [name, value] (name)}
            <tr><td><code>{name}</code></td><td><code>{value}</code></td><td><Button onclick={() => void s7.force(name, null)}>{t("Zwolnij")}</Button></td></tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}

  <section>
    <h2>{t("Zdarzenia CPU")}</h2>
    {#if s.events.length}
      <table class="tia-table">
        <thead><tr><th>{t("Czas")}</th><th>{t("Co się stało")}</th><th>{t("Gdzie")}</th><th>{t("Razy")}</th></tr></thead>
        <tbody>
          {#each s.events as e, i (i)}
            <tr class:bad={e.stopped}>
              <td>{seconds(e.at_ms)}</td>
              <td>{eventText(e)}{e.stopped ? t(". CPU stanęło.") : ""}</td>
              <td>
                {#if e.item}
                  <button type="button" class="link" onclick={() => mirror.openPlace({ item: e.item, network: e.network })}>{e.block}{e.network ? t(", sieć {0}", e.network) : ""}{e.line ? t(", linia {0}", e.line) : ""}</button>
                {:else}{e.block}{/if}
              </td>
              <td>{e.times}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}<p class="none">{t("Program działa bez błędów.")}</p>{/if}
  </section>

  <section>
    <h2>{t("Co symulator pomija")}</h2>
    <p class="about">{t("Wykonuje {0} bloków. {1}", s.blocks, s7.plan ? t("Na wyjścia odpowiada opis ze strony Instalacja; pozostałe wejścia mają wartości, które wpiszesz.") : t("Sprzęt nie istnieje: wejścia mają wartości, które wpiszesz, a wyjścia niczego nie poruszają."))}</p>
    {#each kinds as k (k.kind)}
      <details>
        <summary><b>{k.title}</b> <span>{k.found.length}</span> {k.about}</summary>
        <ul>
          {#each k.found as [text, places] (text)}
            <li>
              <code>{text}</code>
              {#each places.filter((p) => p.item).slice(0, 6) as p, i (i)}
                <button type="button" class="link" onclick={() => mirror.openPlace({ item: p.item, network: p.network })}>{nameOf(p.item)}{p.network ? t(", sieć {0}", p.network) : ""}</button>
              {/each}
              {#if places.length > 6}<small>{t("i {0} dalszych", places.length - 6)}</small>{/if}
            </li>
          {/each}
        </ul>
      </details>
    {:else}<p class="none">{t("Niczego: symulator zna każdą instrukcję tego programu.")}</p>{/each}
  </section>
{/if}

<style>
  section {
    padding: 4px 16px 12px;
    font-size: 14px;
  }
  h2 {
    display: flex;
    gap: 10px;
    align-items: center;
    margin: 12px 0 8px;
    font-size: 14px;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 8px;
  }
  input {
    flex: 0 1 340px;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .bad td {
    background: var(--red-soft);
  }
  .none,
  .about {
    margin: 4px 0;
    color: var(--text-muted);
  }
  .none {
    padding: 4px 0;
  }
  details {
    margin: 6px 0;
    padding: 6px 10px;
    border: 1px solid var(--border);
    background: var(--bg-card);
  }
  summary {
    cursor: pointer;
    color: var(--text-muted);
  }
  summary b {
    color: var(--text);
  }
  summary span {
    padding: 0 7px;
    border-radius: 999px;
    background: var(--bg-hover);
  }
  li {
    margin: 3px 0;
  }
  li .link {
    margin-left: 8px;
  }
  small {
    color: var(--text-muted);
  }
</style>
