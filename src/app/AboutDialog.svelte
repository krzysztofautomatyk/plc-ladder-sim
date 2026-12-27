<script lang="ts">
  /**
   * About the app: version and build, system, links of the project, what the app is
   * not, and the licences of everything in it.
   */
  import { onMount } from "svelte";
  import Dialog from "../shared/components/Dialog.svelte";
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

  const found = $derived(
    licences?.packages.filter((p) =>
      `${p.name} ${p.license}`.toLowerCase().includes(filter.trim().toLowerCase()),
    ) ?? [],
  );

  onMount(() => {
    void api.getAppInfo().then((res) => {
      if (res.ok && res.data) info = res.data;
    });
  });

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

<Dialog
  title="PLC Ladder Simulator Pro"
  subtitle="Edytor LAD i symulator PLC z Modbus TCP i dostępem dla AI przez MCP"
  width={640}
  {onClose}
>
  <div class="version">
    <img src={icon} alt="" width="48" height="48" />
    <strong>Wersja {info?.version ?? "…"}</strong>
    {#if info?.debug}<span class="tia-badge warn">DEBUG</span>{/if}
  </div>

    <div class="tabs" role="tablist">
      <button type="button" role="tab" data-autofocus aria-selected={tab === "about"} onclick={() => (tab = "about")}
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

  {#snippet footer()}
    <button type="button" class="tia-btn" title="Bez ścieżek i danych osobowych" onclick={copy}
      >{copied ? "✓ Skopiowano" : "Kopiuj dane do zgłoszenia"}</button
    >
    <button type="button" class="tia-btn tia-btn-primary" onclick={onClose}>Zamknij</button>
  {/snippet}
</Dialog>

<style>
  .version {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 14px;
  }
  p,
  dl,
  dd,
  ul {
    margin: 0;
  }
  .tabs {
    display: flex;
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
</style>
