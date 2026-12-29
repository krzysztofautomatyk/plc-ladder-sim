<script lang="ts">
  /**
   * About the app: version and build, system, links of the project, what the app is
   * not, and the licences of everything in it.
   */
  import { t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import icon from "../../../src-tauri/icons/128x128.png";
  import { api } from "../../shared/ipc/api";
  import { copyToClipboard } from "../../shared/lib/copyToClipboard";
  import type { AppInfo, ProjectLink } from "../../shared/types";
  import { plc } from "../../shared/stores/plc.svelte";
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
    { id: "documentation", label: t("Dokumentacja") },
    { id: "releases", label: t("Nowe wersje") },
    { id: "issues", label: t("Zgłoś problem") },
    { id: "repository", label: t("Kod źródłowy") },
    { id: "security", label: t("Bezpieczeństwo") },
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
    licences ??= (await import("../../assets/third-party-licenses.json")).default as Licences;
  }

  async function follow(link: ProjectLink) {
    const res = await api.openProjectLink(link);
    error = res.ok ? "" : t("Nie udało się otworzyć przeglądarki: {0}", res.error);
  }

  async function copy() {
    copied = await copyToClipboard(reportText(info, build, plc.status));
    error = copied ? "" : t("Nie udało się skopiować");
  }
</script>

<Dialog
  title={t("PLC Ladder Simulator Pro")}
  subtitle={t("Edytor LAD i symulator PLC z Modbus TCP i dostępem dla AI przez MCP")}
  width={640}
  {onClose}
>
  <div class="version">
    <img src={icon} alt="" width="48" height="48" />
    <strong>{t("Wersja {0}", info?.version ?? "…")}</strong>
    {#if info?.debug}<span class="tia-badge warn">{t("DEBUG")}</span>{/if}
  </div>

    <div class="tabs" role="tablist">
      <button type="button" role="tab" data-autofocus aria-selected={tab === "about"} onclick={() => (tab = "about")}
        >{t("Informacje")}</button
      >
      <button type="button" role="tab" aria-selected={tab === "licences"} onclick={showLicences}
        >{t("Licencje bibliotek")}</button
      >
    </div>

    <div class="body">
      {#if tab === "about"}
        <dl>
          <dt>{t("Build")}</dt>
          <dd><code>{commitText(build)}</code> · {dateText(build)}</dd>
          {#if info}
            <dt>{t("System")}</dt>
            <dd>{systemText(info)}</dd>
            <dt>{t("Środowisko")}</dt>
            <dd>{t("Tauri {0} · WebView {1}", info.tauri_version, info.webview_version ?? t("nieznany"))}</dd>
            {#if info.data_folder}
              <dt>{t("Dane aplikacji")}</dt>
              <dd class="path">{info.data_folder}</dd>
            {/if}
          {/if}
          <dt>{t("Licencja")}</dt>
          <dd>{t("MIT © 2026 PLC Ladder Simulator contributors")}</dd>
        </dl>
        <div class="links">
          {#each LINKS as link (link.id)}
            <button type="button" class="tia-btn" onclick={() => follow(link.id)}>{link.label} ↗</button>
          {/each}
        </div>
        <p class="warning">
          <strong>{t("Narzędzie szkoleniowe i laboratoryjne.")}</strong> {t("Nie jest certyfikowanym sterownikiem bezpieczeństwa. Nie używaj go do sterowania prawdziwymi maszynami.")}
        </p>
      {:else if licences}
        <label>
          {t("Szukaj")}
          <input bind:value={filter} placeholder={t("nazwa lub licencja")} />
          <small>{found.length} {t("z {0} bibliotek", licences.packages.length)}</small>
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
                  {#if p.authors.length > 0}<p>{t("Autorzy: {0}", p.authors.join(", "))}</p>{/if}
                  {#if p.borrowed}
                    <p>{t("Pakiet nie zawiera własnego pliku licencji. Poniżej treść tej samej licencji z innego pakietu.")}</p>
                  {/if}
                  {#each p.texts as text}<pre>{licences.texts[text]}</pre>{/each}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p>{t("Wczytywanie…")}</p>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>

  {#snippet footer()}
    <button type="button" class="tia-btn" title={t("Bez ścieżek i danych osobowych")} onclick={copy}
      >{copied ? t("✓ Skopiowano") : t("Kopiuj dane do zgłoszenia")}</button
    >
    <button type="button" class="tia-btn tia-btn-primary" onclick={onClose}>{t("Zamknij")}</button>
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
