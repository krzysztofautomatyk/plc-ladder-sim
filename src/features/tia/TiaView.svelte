<script lang="ts">
  /**
   * TIA Portal: what do you want to do? Make a project there, send the program, fetch
   * one, or bring both sides together. Engineering projects only; nothing here reaches
   * a real PLC.
   */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import { askNewProject } from "../projects/newProject.svelte";
  import Icon, { type IconName } from "../../shared/components/Icon.svelte";
  import { STATION_NAME, stationContent, stationWatchTable } from "../../shared/samples/siemensStation";
  import type { TiaRequest } from "../../shared/types";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia, type TiaMode } from "./tia.svelte";
  import TiaAccessDialog from "./TiaAccessDialog.svelte";
  import TiaCreate from "./TiaCreate.svelte";
  import TiaFetch from "./TiaFetch.svelte";
  import TiaLog from "./TiaLog.svelte";
  import TiaResultCard from "./TiaResultCard.svelte";
  import TiaSend from "./TiaSend.svelte";
  import TiaSync from "./TiaSync.svelte";
  import TiaTarget from "./TiaTarget.svelte";
  import TiaWhole from "./TiaWhole.svelte";
  import TiaBusy from "./TiaBusy.svelte";
  import TiaBlocks from "./TiaBlocks.svelte";
  import { mirror } from "../mirror/mirror.svelte";

  type Way = Exclude<TiaMode, "home">;
  const WAYS: Record<Way, { title: string; icon: IconName; text: string }> = $derived({
    whole: {
      title: t("Importuj cały projekt"),
      icon: "layers",
      text: t("Urządzenia, sieci, topologia i wszystkie bloki tak, jak wyglądają w TIA Portal. Do przeglądania, bez symulacji."),
    },
    blocks: {
      title: t("Wyślij zmienione bloki"),
      icon: "upload",
      text: t("Bloki z importu, które tu zmieniłeś albo dodałeś, z powrotem do projektu otwartego w TIA Portal. Najpierw plan, stare wersje w kopii."),
    },
    create: {
      title: t("Utwórz projekt w TIA Portal"),
      icon: "file-plus",
      text: t("Nowy projekt z wybranym sterownikiem i Twoim programem. Otworzy się obok aplikacji."),
    },
    send: {
      title: t("Wyślij do TIA Portal"),
      icon: "upload",
      text: t("Twój program do projektu, który masz otwarty w TIA Portal. Najpierw zobaczysz plan zmian."),
    },
    fetch: {
      title: t("Pobierz program do edycji"),
      icon: "download",
      text: t("Program LAD, tagi i bloki danych sterownika do edytora i symulacji. Projekt w TIA Portal się nie zmieni."),
    },
    sync: {
      title: t("Synchronizuj"),
      icon: "swap",
      text: t("Pracowałeś po obu stronach? Zobacz różnice, wybierz wersje i wyrównaj obie strony."),
    },
  });

  /** The request of an AI client that the user is working on. */
  let answering = $state.raw<TiaRequest | null>(null);
  const siemens = $derived(plc.controller === "siemens");
  const busy = $derived(!!tia.busy);
  const installed = $derived(tia.status?.installed ?? []);
  const noAccess = $derived(!!tia.access && !tia.access.active);

  onMount(() => {
    void tia.lookAtAccess();
    if (!tia.status) void tia.refresh();
  });

  async function done(note: string) {
    const request = answering;
    answering = null;
    if (request) await tia.decide(request.id, true, note);
  }

  /** Goes where the request points; there the user sees the plan and decides. */
  async function review(request: TiaRequest) {
    answering = request;
    tia.open(request.direction === "to_tia" ? "send" : "fetch");
    await tia.refresh();
    const session = tia.status?.sessions.find((s) => s.processId === request.target.processId);
    if (!session) {
      tia.error = t("TIA Portal z tej prośby nie jest już uruchomione.");
      return;
    }
    await tia.connect(session, request.target.cpu);
    if (!tia.target) return;
    if (request.direction === "to_tia") await tia.plan(plc.tiaProject());
    else await tia.read();
  }

  async function reject(request: TiaRequest) {
    const note = await dialogs.prompt({
      title: t("Odrzucić prośbę?"),
      label: t("Powód dla AI"),
      value: t("Nie teraz"),
      confirmLabel: t("Odrzuć"),
    });
    if (note === null) return;
    if (answering?.id === request.id) answering = null;
    await tia.decide(request.id, false, note);
  }

  const openStation = () => plc.newProject(STATION_NAME, "siemens", stationContent(), stationWatchTable());
</script>

<div class="lad-paper tia-flow">
  <div class="tia-page-header">
    <div>
      <h1>{tia.mode === "home" ? "TIA Portal" : WAYS[tia.mode].title}</h1>
      <p>
        {#if tia.mode === "home"}
          {t("Program przechodzi między aplikacją a projektem TIA Portal. Do prawdziwego sterownika wgrywasz go sam w TIA Portal.")}
        {:else}
          {WAYS[tia.mode].text}
        {/if}
      </p>
    </div>
    <div class="tia-actions">
      {#if tia.mode !== "home"}
        <Button disabled={busy} onclick={() => tia.open("home")}>
          <Icon name="chevron-left" size={16} /> {t("Wróć")}
        </Button>
      {/if}
      <Button disabled={busy} onclick={() => tia.refresh()}>
        <Icon name="refresh" size={16} /> {t("Odśwież")}
      </Button>
      <Button disabled={busy} onclick={() => tia.checkAccess()}>
        <Icon name={tia.access?.active ? "check" : "lock"} size={16} /> {t("Sprawdź dostęp")}
      </Button>
    </div>
  </div>

  <div class="body">
    <TiaBusy />
    {#if noAccess}
      <div class="notice wide">
        <span>
          {#if tia.access?.member}
            {t("Konto jest w grupie „Siemens TIA Openness”, ale Windows uwzględni to dopiero po ponownym uruchomieniu.")}
          {:else}
            {t("Konto {0} nie ma dostępu do TIA Portal, więc transfer się nie uda.", tia.access?.user)}
          {/if}
        </span>
        <Button kind="primary" disabled={busy} onclick={() => tia.checkAccess()}
          >{t("Napraw dostęp")}</Button
        >
      </div>
    {/if}
    {#if tia.error && !tia.askingAccess}
      <p class="fault-banner" role="alert">{tia.error}</p>
    {/if}

    {#each tia.waiting as request (request.id)}
      <section class="card asked">
        <h2><Icon name="bot" size={16} /> {t("{0} prosi o transfer: {1}", request.client, request.title)}</h2>
        <p>
          {t("{0} · CPU", request.direction === "to_tia" ? t("Z aplikacji do TIA Portal") : t("Z TIA Portal do aplikacji"))}
          <strong>{request.target.cpu}</strong>
        </p>
        <p class="summary">{request.summary}</p>
        <div class="row">
          <Button
            kind="primary"
            disabled={busy || (!siemens && request.direction === "to_tia")}
            onclick={() => review(request)}>{t("Sprawdź")}</Button
          >
          <Button disabled={busy} onclick={() => reject(request)}>{t("Odrzuć")}</Button>
          {#if answering?.id === request.id}<span class="muted">{t("Poniżej widzisz, co ta prośba zmieni.")}</span>{/if}
        </div>
      </section>
    {/each}

    {#if tia.mode === "home"}
      <div class="facts">
        <span class:good={installed.length > 0}>
          <Icon name={installed.length ? "check" : "info"} size={16} />
          {installed.length ? t("TIA Portal {0}", installed.map((i) => `V${i.version}`).join(", ")) : t("Nie znaleziono TIA Portal")}
        </span>
        <span class:good={tia.access?.active}>
          <Icon name={tia.access?.active ? "check" : "info"} size={16} />
          {tia.access?.active ? t("Dostęp jest") : t("Dostęp niesprawdzony")}
        </span>
        <span class:good={siemens}>
          <Icon name={siemens ? "check" : "info"} size={16} />
          {t("Otwarty projekt: {0}{1}", plc.projectName, siemens ? "" : t(" (PLC Sim)"))}
        </span>
      </div>
      <h2 class="question">{t("Co chcesz zrobić?")}</h2>
      <div class="ways">
        {#each Object.entries(WAYS) as [mode, way] (mode)}
          <button
            type="button"
            class="way"
            disabled={busy || (!siemens && mode !== "fetch" && mode !== "whole") || (mode === "blocks" && !mirror.index)}
            onclick={() => tia.open(mode as Way)}
          >
            <span class="icon"><Icon name={way.icon} size={24} /></span>
            <strong>{way.title}</strong>
            <span>{way.text}</span>
          </button>
        {/each}
      </div>
      <section class="card example">
        <span class="icon"><Icon name="sparkles" size={20} /></span>
        <div>
          <strong>{siemens ? t("Chcesz najpierw spróbować?") : t("Do wysyłania potrzebny jest projekt Siemens")}</strong>
          <p>
            {t("Gotowa")} <strong>{t("przepompownia ścieków")}</strong>{t(": dwie pompy na zmianę, alarmy i zbiornik, który sam się napełnia. Działa od razu po kliknięciu Start PLC i można ją przenieść do TIA Portal.")}
          </p>
        </div>
        <div class="row">
          <Button kind="primary" disabled={busy || plc.busy} onclick={openStation}
            >{t("Otwórz przepompownię")}</Button
          >
          {#if !siemens}
            <Button onclick={askNewProject}>{t("Nowy projekt…")}</Button>
          {/if}
        </div>
      </section>
    {:else}
      {#if tia.mode === "create"}
        <TiaCreate />
      {:else if tia.mode === "whole"}
        <TiaWhole />
      {:else}
        {#if !tia.result}<TiaTarget />{/if}
        {#if tia.mode === "send"}
          <TiaSend onDone={done} />
        {:else if tia.mode === "blocks"}
          <TiaBlocks />
        {:else if tia.mode === "fetch"}
          <TiaFetch onDone={done} />
        {:else}
          <TiaSync />
        {/if}
      {/if}
      <TiaResultCard />
    {/if}
    <TiaLog />
  </div>
</div>

{#if tia.askingAccess}<TiaAccessDialog />{/if}

<style>
  .body {
    padding: 14px;
    display: grid;
    gap: 14px;
    max-width: 1040px;
    font-size: 14px;
  }
  /* The parts of the flow share one look. */
  .tia-flow :global(.card) {
    border: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    padding: 14px;
    display: grid;
    gap: 12px;
    min-width: 0;
  }
  .tia-flow :global(.card h2) {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .tia-flow :global(.card p) {
    margin: 0;
  }
  .tia-flow :global(.number) {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--cds-text-on-color);
    font-size: 14px;
  }
  .tia-flow :global(.row) {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .tia-flow :global(.muted) {
    color: var(--text-muted);
  }
  .tia-flow :global(.big) {
    min-height: 36px;
    padding-inline: 18px;
    font-size: 14px;
  }
  .tia-flow :global(.check) {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .tia-flow :global(.check input) {
    flex-shrink: 0;
    margin: 0;
  }
  .tia-flow :global(.scroll) {
    max-height: 340px;
    overflow: auto;
    border: 1px solid var(--tia-border);
  }
  .tia-flow :global(.notice) {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border: 1px solid var(--amber);
    background: var(--amber-soft);
  }
  .tia-flow :global(.good-note) {
    padding: 10px 12px;
    border: 1px solid var(--green);
    background: var(--green-soft);
    color: var(--green-text);
  }
  .tia-flow :global(.spinner) {
    display: inline-block;
    width: 11px;
    height: 11px;
    border: 2px solid var(--accent);
    border-right-color: transparent;
    border-radius: 50%;
    animation: tia-turn 0.9s linear infinite;
  }
  @keyframes -global-tia-turn {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .tia-flow :global(.spinner) {
      animation-duration: 4s;
    }
  }
  .wide span {
    flex: 1;
  }
  .asked {
    border-color: var(--accent);
  }
  .summary {
    white-space: pre-wrap;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .facts span {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 5px 12px;
    border: 1px solid var(--tia-border);
    border-radius: 999px;
    background: var(--bg-card-2);
    color: var(--text-muted);
  }
  .facts .good {
    color: var(--green-text);
    border-color: color-mix(in srgb, var(--green) 45%, var(--tia-border));
  }
  .question {
    margin: 4px 0 0;
    font-size: 20px;
  }
  .ways {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(max(300px, 40%), 1fr));
    gap: 12px;
  }
  .way {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 14px;
    align-items: center;
    text-align: left;
    padding: 18px;
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .way .icon {
    grid-row: 1 / 3;
  }
  .way strong {
    font-size: 16px;
  }
  .way > span:last-child {
    color: var(--text-muted);
  }
  .way:hover:not(:disabled),
  .way:focus-visible {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .way:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .icon {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .tia-flow .example {
    grid-template-columns: auto 1fr auto;
    align-items: center;
  }
  @media (max-width: 900px) {
    .tia-flow .example {
      grid-template-columns: auto 1fr;
    }
  }
</style>
