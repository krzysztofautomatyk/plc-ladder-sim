<script lang="ts">
  /** Beside the drawing: one signal or drive with all that is known about it, else the search. */
  import { t } from "../../../shared/i18n/index.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { api } from "../../../shared/ipc/api";
  import { labelOf, mirror } from "../../mirror/mirror.svelte";
  import type { MirrorUse } from "../../../shared/types/mirror";
  import { DRIVE_STATES } from "../../sim7/plant";
  import { s7 } from "../../sim7/s7.svelte";
  import SimValue from "../../sim7/SimValue.svelte";
  import Trace from "../../sim7/Trace.svelte";
  import Effects from "../drawing/Effects.svelte";
  import { keyOf, matching, plain, SHAPES, SURE, sureOf, WHAT } from "../signals";
  import { signs } from "../drawing/signs.svelte";

  const MOST = 60;
  let search = $state("");
  const found = $derived(search.trim() ? matching(signs.all, search) : []);
  const name = $derived(signs.chosen);
  const signal = $derived(name ? signs.signal(name) : undefined);
  const spot = $derived(signs.spots.get(keyOf(name)));
  const sure = $derived(sureOf(signal, spot?.mark));
  const channels = $derived(name ? [signal?.name ?? name, signal?.second ?? spot?.mark.second ?? ""].filter(Boolean) : []);
  const now = $derived(s7.on ? s7.value(name) : null);
  const bit = $derived(now?.type === "Bool");
  const odd = $derived(name ? signs.unusual(spot?.mark ?? { to: name, second: signal?.second }) : []);
  $effect(() => s7.want(channels));

  let uses = $state.raw<MirrorUse[] | null>(null);
  let allUses = $state(false);
  $effect(() => {
    const wanted = name;
    uses = null;
    allUses = false;
    if (!wanted || !mirror.id) return;
    void api.tiaMirrorUses(mirror.id, wanted, null).then((res) => {
      if (signs.chosen === wanted) uses = res.data ?? [];
    });
  });
  const ACCESS = { R: "czyta", W: "zapisuje", RW: t("czyta i zapisuje"), "": t("w tekście") };

  const driveNo = $derived((s7.plan?.drives ?? []).findIndex((d) => d.name === signs.drive));
  const drive = $derived(s7.picture?.drives[driveNo] ?? null);
</script>

<aside aria-label={t("Sygnały na rysunku")}>
  <div class="find">
    <input type="search" placeholder={t("Nazwa, adres, komentarz…")} aria-label={t("Znajdź sygnał")} bind:value={search} />
    <button type="button" class="tia-btn" aria-label={t("Zamknij panel sygnałów")} title={t("Zamknij")} onclick={() => ((signs.panel = false), (signs.chosen = ""), (signs.drive = ""), (signs.picked = null))}>×</button>
  </div>
  {#if search.trim()}
    <ul class="found">
      {#each found.slice(0, MOST) as s (s.name)}
        <li><button type="button" class="link" onclick={() => ((search = ""), signs.show(s.name))}>{plain(s.name)}</button> <small>{s.address}{signs.spots.has(keyOf(s.name)) ? "" : t(" · bez miejsca")}{s.comment ? ` · ${s.comment}` : ""}</small></li>
      {:else}<li>{t("Nie ma takiego sygnału.")}</li>{/each}
      {#if found.length > MOST}<li><small>{t("i {0} dalszych", found.length - MOST)}</small></li>{/if}
    </ul>
  {:else if name}
    <h3>{plain(name)}</h3>
    {#if signal}
      <p>{signal.comment || t("Bez komentarza")}</p>
      <dl>
        <dt>{t("Adres")}</dt><dd><code>{signal.address}</code> {signal.type}</dd>
        <dt>{t("Rodzaj")}</dt><dd>{SHAPES()[signal.shape]}{WHAT()[signal.what] ? `, ${WHAT()[signal.what]}` : ""}</dd>
        <dt>{t("Moduł")}</dt><dd>{[signal.device, signal.module].filter(Boolean).join(", ") || t("nieznany")}</dd>
        {#if signal.second}<dt>{t("Kanały")}</dt><dd>{t("dwa: {0} i {1}", plain(signal.name), plain(signal.second))}</dd>{/if}
      </dl>
    {:else}<p class="doubt">{t("Tego sygnału nie ma wśród wejść i wyjść programu.")}</p>{/if}
    {#if s7.on}
      <dl>{#each channels as c, n (c)}<dt>{channels.length > 1 ? t("Kanał {0}", n + 1) : t("Wartość")}</dt><dd>{#if s7.value(c)}<SimValue name={c} />{:else}{t("nieznana")}{/if}</dd>{/each}</dl>
      {#each odd as text (text)}<p class="doubt">{text}</p>{/each}
    {:else}<p>{t("Wartość będzie widoczna po „Symuluj program”.")}</p>{/if}
    {#if signs.given.get(keyOf(name))}<p>{t("Na początku dostaje {0}{1}.", signs.given.get(keyOf(name))?.value, signs.given.get(keyOf(name))?.assumed ? t(" (założenie)") : "")}</p>{/if}

    {#if signal}
      <section>
        <h4>{t("Safety")}</h4>
        <p class:doubt={sure === "name" || sure === "stale"}>{sure ? SURE()[sure] : t("Nic nie wskazuje na to, że to sygnał safety.")}</p>
        {#if !spot}<p>{t("Potwierdzić można sygnał, który ma miejsce na rysunku.")}</p>
        {:else if spot.mark.confirmed}
          <p><small>{t("Zapis: {0}", spot.mark.confirmed)}</small></p>
          {#if sure === "stale"}<button type="button" class="tia-btn" onclick={() => void signs.confirm(signal, true)}>{t("Potwierdź dla {0}", signal.address)}</button>{/if}
          <button type="button" class="tia-btn" onclick={() => void signs.confirm(signal, false)}>{t("Cofnij potwierdzenie")}</button>
        {:else if sure !== "config"}<button type="button" class="tia-btn" title={t("Zapisuje w projekcie datę i adres, a w dzienniku wpis")} onclick={() => void signs.confirm(signal, true)}>{t("Potwierdzam: to sygnał safety")}</button>{/if}
      </section>
    {/if}

    {#if signs.driveOfChosen}<p>{t("To moment napędu")} <button type="button" class="link" onclick={() => signs.chooseDrive(signs.driveOfChosen)}>{signs.driveOfChosen}</button>.</p>{/if}
    {#each signs.ofChosen as { source, link } (source.name)}
      <section>
        <h4>{t("Gdy zmieni się na {0}", source.value)}</h4>
        <p>{source.drives.length ? t("Moment tracą ({0}): {1}.", source.drives.length, source.drives.join(", ")) : t("Żaden napęd nie traci momentu.")}</p>
        {#if !link?.sure}<p class="doubt">{t("Styk obwodu")} <code>{source.name}</code> {t("powiązano z tym sygnałem po nazwie.")}</p>{/if}
      </section>
    {/each}

    {#if s7.on && bit && now}
      <section>
        <h4>{t("Co ustawia ten sygnał")}</h4>
        <Trace neutral missing={[{ name, value: now.value, wanted: now.value === "TRUE" ? "FALSE" : "TRUE" }]} />
      </section>
    {/if}
    <section>
      <h4>{t("W programie {0}", uses ? `(${uses.length})` : "")}</h4>
      {#if !uses}<p>{t("Szukanie…")}</p>
      {:else}
        <ul>
          {#each allUses ? uses : uses.slice(0, 8) as u, i (i)}
            {@const item = mirror.items.get(u.item)}
            <li><button type="button" class="link" disabled={!item} onclick={() => mirror.openPlace({ item: u.item, network: u.network }, name)}>{t("{0}, sieć {1}", item ? labelOf(item) : t("blok {0}", u.item), u.network)}</button> <small>{ACCESS[u.access]}</small></li>
          {:else}<li>{t("Program nie używa tego sygnału wprost.")}</li>{/each}
        </ul>
        {#if uses.length > 8}<button type="button" class="tia-btn" onclick={() => (allUses = !allUses)}>{allUses ? t("Pokaż mniej") : t("Pokaż wszystkie")}</button>{/if}
      {/if}
    </section>
  {:else if signs.drive}
    <h3>{t("Napęd {0}", signs.drive)}</h3>
    {#if drive}<p>{DRIVE_STATES()[drive.state]}{t(", {0} obr./min", Math.round(drive.speed))}</p>{/if}
    <section>
      <h4>{t("Co go zatrzymuje")}</h4>
      {#if !signs.effects}<p>{t("Najpierw policz skutki poniżej.")}</p>
      {:else if signs.effects.dead.includes(signs.drive)}<p class="doubt">{t("Napęd nie miał momentu już przed próbą, więc jej wynik nic o nim nie mówi.")}</p>
      {:else if signs.effects.unknown.includes(signs.drive)}<p class="doubt">{t("W opisie instalacji ten napęd nie ma bitu STO.")}</p>
      {:else}
        <p>{t("Zmiana jednego z tych styków odłącza jego moment ({0}):", signs.stopping.length)}</p>
        <ul>
          {#each signs.stopping as { source, link } (source.name)}
            <li>{#if link}<button type="button" class="link" onclick={() => signs.show(link.signal.name)}>{plain(link.signal.name)}</button> <small>{WHAT()[link.signal.what] ?? ""}</small>{:else}<code>{source.name}</code>{/if}</li>
          {:else}<li>{t("Żaden z wypróbowanych styków.")}</li>{/each}
        </ul>
        {#if signs.stopping.some((c) => c.link && !c.link.sure)}<p class="doubt">{t("Część styków obwodu powiązano z sygnałami tylko po nazwie.")}</p>{/if}
      {/if}
    </section>
  {:else}
    <h3>{t("Sygnały")}</h3>
    <p>{t("Kliknij sygnał albo napęd na rysunku. Kółkiem myszy z {0} przybliżasz, przeciąganiem tła przesuwasz.", navigator.platform.startsWith("Mac") ? "⌘" : t("Ctrl"))}</p>
    <table class="legend">
      <tbody>
        <tr><td><svg viewBox="-9 -9 18 18"><circle r="6.6" /></svg></td><td>{t("wejście")}</td><td><svg viewBox="-9 -9 18 18"><rect x="-6" y="-6" width="12" height="12" /></svg></td><td>{t("wyjście")}</td></tr>
        <tr><td><svg viewBox="-10 -9 20 18"><rect x="-9" y="-5" width="18" height="10" rx="5" /></svg></td><td>{t("wartość")}</td><td><svg viewBox="-9 -9 18 18"><path d="M0-8L8 0L0 8L-8 0Z" /></svg></td><td>{t("komunikacja")}</td></tr>
        <tr><td><svg viewBox="-11 -11 22 22"><path class="ring" d="M-4.2-10H4.2L10-4.2V4.2L4.2 10H-4.2L-10 4.2V-4.2Z" /></svg></td><td>{t("safety: F pewne")}</td><td><svg viewBox="-11 -11 22 22"><path class="ring doubt" d="M-4.2-10H4.2L10-4.2V4.2L4.2 10H-4.2L-10 4.2V-4.2Z" /></svg></td><td>{t("safety: ? tylko z nazwy")}</td></tr>
      </tbody>
    </table>
    <p>{t("Pełny znak to 1, pusty to 0, kreskowany nie ma danych. Kłódka: wymuszony. Z: wartość założona. ≠: kanały się różnią. Przerywana ramka grupy: propozycja.")}</p>
  {/if}
  {#if signs.picked}<p class="picked">{t("Na rysunku wyróżniono: {0}.", signs.picked.title)} <button type="button" class="link" onclick={() => (signs.picked = null)}>{t("Wyłącz")}</button></p>{/if}
  {#if s7.plan?.drives?.length}<Effects />{/if}
  <p class="model"><Icon name="warning" size={12} /> {t("Model, nie dowód bezpieczeństwa.")}</p>
</aside>

<style>
  aside {
    flex: 0 0 330px;
    padding: 10px 12px 24px;
    overflow-y: auto;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: 12px;
  }
  .find {
    display: flex;
    gap: 6px;
    margin-bottom: 8px;
  }
  .find input {
    flex: 1;
    min-width: 0;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }
  h4 {
    margin: 0 0 4px;
    font-size: 12px;
  }
  section {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }
  p {
    margin: 4px 0;
    line-height: 1.45;
  }
  small {
    color: var(--text-muted);
  }
  .doubt {
    color: var(--amber-text);
  }
  dl {
    display: grid;
    grid-template-columns: 62px 1fr;
    gap: 3px 8px;
    margin: 6px 0;
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  ul {
    margin: 4px 0;
    padding: 0;
    list-style: none;
  }
  li {
    margin: 3px 0;
    overflow-wrap: anywhere;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .legend td {
    padding: 2px 6px 2px 0;
  }
  .legend svg {
    display: block;
    width: 20px;
    height: 20px;
    fill: #fff;
    stroke: #1f2937;
    stroke-width: 1.1;
  }
  .legend .ring {
    fill: #ffd21f;
  }
  .legend .doubt {
    fill: #fff5c2;
    stroke-dasharray: 2.2 1.6;
  }
  .picked {
    padding: 6px 8px;
    border-left: 3px solid #c2410c;
    background: var(--bg-card);
  }
  .model {
    margin-top: 14px;
    color: var(--text-muted);
    font-weight: 600;
  }
</style>
