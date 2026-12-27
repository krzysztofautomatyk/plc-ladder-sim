<script lang="ts">
  /**
   * About the app: version and build, system, links of the project, what the app is
   * not, and the licences of everything in it.
   */
  import { onMount } from "svelte";
  import icon from "../../src-tauri/icons/128x128.png";
  import { api } from "../shared/lib/api";
  import { copyToClipboard } from "../shared/lib/copyToClipboard";
  import type { AppInfo, ProjectLink } from "../shared/lib/types";
  import { plc } from "../shared/stores/plc.svelte";
  import { commitText, dateText, reportText, systemText } from "./aboutText";

  let { onClose }: { onClose: () => void } = $props();

  interface Licences {
    packages: {
      name: string;
      version: string;
      license: string;
      url: string;
      authors: string[];
      texts: number[];
      borrowed?: boolean;
    }[];
    texts: string[];
  }

  const build = __BUILD__;
  const LINKS: { id: ProjectLink; label: string }[] = [
    { id: "documentation", label: "Dokumentacja" },
    { id: "releases", label: "Nowe wersje" },
    { id: "issues", label: "Zgłoś problem" },
    { id: "repository", label: "Kod źródłowy" },
    { id: "security", label: "Bezpieczeństwo" },
  ];

  let info = $state<AppInfo | null>(null);
  let tab = $state<"about" | "licences">("about");
  let licences = $state.raw<Licences | null>(null);
  let filter = $state("");
  let open = $state<string | null>(null);
  let copied = $state(false);
  let error = $state("");
  let box: HTMLDivElement | undefined = $state();

  const found = $derived(
    licences?.packages.filter((p) =>
      `${p.name} ${p.license}`.toLowerCase().includes(filter.trim().toLowerCase()),
    ) ?? [],
  );

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    box?.querySelector<HTMLButtonElement>("button")?.focus();
    void api.getAppInfo().then((res) => {
      if (res.ok && res.data) info = res.data;
    });
    return () => previous?.focus?.();
  });

  /** Captured on the window: the editor inserts instructions on single keys. */
  function onKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key !== "Tab" || !box) return;
    const stops = [...box.querySelectorAll<HTMLElement>("button, input")];
    const at = stops.indexOf(document.activeElement as HTMLElement);
    const next = e.shiftKey ? at - 1 : at + 1;
    if (at < 0 || next < 0 || next >= stops.length) {
      e.preventDefault();
      stops.at(e.shiftKey ? -1 : 0)?.focus();
    }
  }

  async function showLicences() {
    tab = "licences";
    // Large, so it is read only when somebody wants to see it.
    licences ??= (await import("../assets/third-party-licenses.json")).default as Licences;
  }

  async function follow(link: ProjectLink) {
    const res = await api.openProjectLink(link);
    error = res.ok ? "" : `Nie udało się otworzyć przeglądarki: ${res.error}`;
  }

  async function copy() {
    copied = await copyToClipboard(reportText(info, build, plc.status));
    error = copied ? "" : "Nie udało się skopiować";
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dlg" role="dialog" aria-modal="true" aria-labelledby="about-title" bind:this={box}>
    <header>
      <img src={icon} alt="" width="64" height="64" />
      <div>
        <h2 id="about-title">PLC Ladder Simulator Pro</h2>
        <p>
          <strong>Wersja {info?.version ?? "…"}</strong>
          {#if info?.debug}<span class="tia-badge warn">DEBUG</span>{/if}
        </p>
        <p class="sub">Edytor LAD i symulator PLC z Modbus TCP i dostępem dla AI przez MCP</p>
      </div>
      <button type="button" class="close" aria-label="Zamknij" onclick={onClose}>×</button>
    </header>

    <div class="tabs" role="tablist">
      <button type="button" role="tab" aria-selected={tab === "about"} onclick={() => (tab = "about")}
        >Informacje</button
      >
      <button type="button" role="tab" aria-selected={tab === "licences"} onclick={showLicences}
        >Licencje bibliotek</button
      >
    </div>

    <div class="body">
      {#if tab === "about"}
        <dl>
          <dt>Build</dt>
          <dd><code>{commitText(build)}</code> · {dateText(build)}</dd>
          {#if info}
            <dt>System</dt>
            <dd>{systemText(info)}</dd>
            <dt>Środowisko</dt>
            <dd>Tauri {info.tauri_version} · WebView {info.webview_version ?? "nieznany"}</dd>
            {#if info.data_folder}
              <dt>Dane aplikacji</dt>
              <dd class="path">{info.data_folder}</dd>
            {/if}
          {/if}
          <dt>Licencja</dt>
          <dd>MIT © 2026 PLC Ladder Simulator contributors</dd>
        </dl>
        <div class="links">
          {#each LINKS as link (link.id)}
            <button type="button" class="tia-btn" onclick={() => follow(link.id)}>{link.label} ↗</button>
          {/each}
        </div>
        <p class="warning">
          <strong>Narzędzie szkoleniowe i laboratoryjne.</strong> Nie jest certyfikowanym sterownikiem bezpieczeństwa.
          Nie używaj go do sterowania prawdziwymi maszynami.
        </p>
      {:else if licences}
        <label>
          Szukaj
          <input bind:value={filter} placeholder="nazwa lub licencja" />
          <small>{found.length} z {licences.packages.length} bibliotek</small>
        </label>
        <ul>
          {#each found as p (`${p.name} ${p.version}`)}
            {@const key = `${p.name} ${p.version}`}
            <li>
              <button
                type="button"
                aria-expanded={open === key}
                onclick={() => (open = open === key ? null : key)}
              >
                <strong>{p.name}</strong> {p.version} <span>{p.license}</span>
              </button>
              {#if open === key}
                <div class="licence">
                  {#if p.url}<p><code>{p.url}</code></p>{/if}
                  {#if p.authors.length > 0}<p>Autorzy: {p.authors.join(", ")}</p>{/if}
                  {#if p.borrowed}
                    <p>Pakiet nie zawiera własnego pliku licencji. Poniżej treść tej samej licencji z innego pakietu.</p>
                  {/if}
                  {#each p.texts as text}<pre>{licences.texts[text]}</pre>{/each}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p>Wczytywanie…</p>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>

    <footer>
      <button type="button" class="tia-btn" title="Bez ścieżek i danych osobowych" onclick={copy}
        >{copied ? "✓ Skopiowano" : "Kopiuj dane do zgłoszenia"}</button
      >
      <button type="button" class="tia-btn tia-btn-primary" onclick={onClose}>Zamknij</button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 99500;
    background: rgba(15, 25, 35, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .dlg {
    width: min(640px, 100%);
    max-height: min(600px, 100%);
    display: flex;
    flex-direction: column;
    background: var(--bg-card-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
    box-shadow: 0 16px 50px rgba(0, 0, 0, 0.35);
    font-size: 12px;
  }
  header {
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 16px;
    color: var(--text-strong);
    background: var(--bg-chrome);
  }
  h2,
  p,
  dl,
  dd,
  ul {
    margin: 0;
  }
  h2 {
    font-size: 19px;
  }
  header p {
    margin-top: 4px;
  }
  header .sub {
    color: #b9cbd8;
  }
  header .tia-badge {
    margin-left: 6px;
  }
  .close {
    margin-left: auto;
    align-self: flex-start;
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 22px;
    line-height: 1;
    cursor: pointer;
  }
  .tabs {
    display: flex;
    background: var(--bg-card-2);
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    border: none;
    background: none;
    padding: 9px 16px;
    cursor: pointer;
    border-bottom: 3px solid transparent;
  }
  .tabs [aria-selected="true"] {
    font-weight: 700;
    border-bottom-color: var(--tia-blue-dark);
    background: var(--bg-card-2);
  }
  .body {
    padding: 16px;
    overflow: auto;
    display: grid;
    gap: 14px;
    align-content: start;
    min-height: 250px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 7px 16px;
  }
  dt {
    color: var(--tia-muted);
  }
  dd,
  pre {
    user-select: text;
  }
  .path,
  .licence code {
    overflow-wrap: anywhere;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .warning {
    background: var(--amber-soft);
    border-left: 4px solid var(--tia-warn);
    padding: 9px 12px;
  }
  .error {
    color: var(--tia-fault);
  }
  ul {
    list-style: none;
    padding: 0;
  }
  li > button {
    width: 100%;
    text-align: left;
    border: none;
    border-bottom: 1px solid #dde3e7;
    background: none;
    padding: 6px 4px;
    cursor: pointer;
  }
  li > button:hover {
    background: var(--bg-card-2);
  }
  li span {
    float: right;
    color: var(--tia-muted);
  }
  .licence {
    padding: 8px;
    display: grid;
    gap: 6px;
    background: var(--bg-card);
  }
  pre {
    margin: 0;
    max-height: 220px;
    overflow: auto;
    white-space: pre-wrap;
    font-size: 11px;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--border);
    background: var(--bg-card-2);
  }
</style>
