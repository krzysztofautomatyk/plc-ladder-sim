<script lang="ts">
  /**
   * MCP server for AI clients: start and stop, clients with their tokens, files
   * for the client, a test of the connection and the latest calls.
   */
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { onlyAllowed } from "../../shared/lib/onlyAllowed";
  import { CLIENT_NAME_RULE } from "../../shared/lib/typingRules";
  import { plc } from "../../shared/stores/plc.svelte";
  import { mcp } from "../../shared/stores/mcp.svelte";
  import type { McpCheck, McpClient, McpRole } from "../../shared/types";
  import ProposalPanel from "./ProposalPanel.svelte";
  import { copyToClipboard } from "../../shared/lib/copyToClipboard";
  import { downloadText } from "../../shared/lib/downloadText";
  import { CLAUDE_REMOVE, claudeCommand, mcpJson, scopeText, type ClientAccess } from "./clientFiles";
  import { instruction } from "./instruction";

  const status = $derived(mcp.status);
  const locked = $derived(mcp.busy || !status || status.read_only);

  let port = $state<number | null>(null);
  let name = $state("claude");
  let role = $state<McpRole>("engineer");
  let allTags = $state(true);
  let chosen = $state<string[]>([]);
  let days = $state(90);
  let copied = $state("");
  let removing = $state<string | null>(null);

  const nameOk = $derived(/^[a-z0-9_-]{1,32}$/.test(name));
  const nameTaken = $derived(status?.clients.some((c) => c.id === name) ?? false);
  const canAdd = $derived(
    !locked && nameOk && !nameTaken && (role !== "viewer" || allTags || chosen.length > 0),
  );
  const created = $derived.by(() => {
    const client = status?.clients.find((c) => c.id === mcp.created?.id);
    return client && mcp.created ? access(client, mcp.created.token) : null;
  });

  function access(client: McpClient, token: string | null): ClientAccess {
    return {
      id: client.id,
      role: client.role,
      tags: client.tags,
      expiresAt: client.expires_at,
      url: status?.url ?? "",
      token,
    };
  }

  async function add() {
    const tags = role !== "viewer" ? [] : allTags ? ["*"] : [...chosen];
    if (await mcp.add(name, role, tags, days)) {
      copied = "";
      name = "";
      chosen = [];
    }
  }

  async function copy(what: string, text: string) {
    copied = (await copyToClipboard(text)) ? what : "";
    if (!copied) mcp.error = t("Nie udało się skopiować do schowka");
  }

  const saveInstruction = (a: ClientAccess) =>
    downloadText(`plc-sim-mcp-${a.id}-instrukcja.md`, instruction(a));

  const CHECKS: Record<McpCheck["id"], { label: string; help: string }> = {
    clients: { label: t("Ważni klienci"), help: t("Dodaj klienta albo odnów dostęp po terminie.") },
    tags: { label: t("Tagi do odczytu"), help: t("Dodaj tagi w widoku PLC tags.") },
    engine: { label: t("Symulacja"), help: t("Kliknij ▶ RUN, żeby wartości były aktualne.") },
    server: { label: t("Serwer nasłuchuje"), help: t("Kliknij „Uruchom serwer”.") },
    door: { label: t("Odmowa bez tokenu"), help: t("Pod tym portem może działać inny program.") },
    login: { label: t("Logowanie tokenem"), help: t("Token nie pasuje do klienta.") },
    tools: { label: t("Lista narzędzi"), help: "" },
    read: { label: t("Odczyt stanu"), help: "" },
  };
  const STATES: Record<McpCheck["state"], { label: string; badge: string }> = {
    ok: { label: "OK", badge: "run" },
    warn: { label: t("UWAGA"), badge: "warn" },
    fail: { label: t("BŁĄD"), badge: "fault" },
    skipped: { label: t("POMINIĘTO"), badge: "" },
  };
  const DECIDED = {
    pending: "czeka",
    applying: t("w trakcie wgrywania"),
    applied: "zastosowana",
    rejected: "odrzucona",
    superseded: t("zastąpiona nowszą"),
  };
  const decided = $derived(mcp.proposals.filter((p) => !mcp.waiting.includes(p)));
  const time = (iso: string) => new Date(iso).toLocaleTimeString(localeTag());
</script>

<div class="lad-paper">
  <div class="tia-page-header">
    <div>
      <h1>{t("MCP (AI) — Claude i inne klienty")}</h1>
      <p>
        {t("Z dostępem „Programowanie” AI czyta cały projekt i pisze programy oraz mapy Modbus, które czekają tu na Twoją zgodę. Dopiero „Pełny dostęp” pozwala mu sterować symulacją. Serwer jest dostępny wyłącznie z tego komputera.")}
      </p>
    </div>
  </div>

  <div class="mcp-body">
    {#if mcp.error}
      <p class="fault-banner" role="alert">{mcp.error}</p>
    {/if}

    {#if mcp.reviewing}
      {#key mcp.reviewing.id}
        <ProposalPanel proposal={mcp.reviewing} />
      {/key}
    {/if}
    {#if plc.projectBefore}
      <p class="mcp-row">
        <button type="button" class="tia-btn" disabled={plc.applying} onclick={() => plc.restoreProject()}
          >{t("↩ Przywróć projekt sprzed ostatniej propozycji")}</button
        >
        <span class="mcp-note">{t("Program, tagi i mapa Modbus. Wartości w pamięci nie wracają.")}</span>
      </p>
    {/if}

    <section class="mcp-card">
      <h3>{t("1. Serwer")}</h3>
      {#if status}
        <div class="mcp-row">
          <label>
            {t("Port")}
            <NumberInput
              min={1}
              max={65535}
              label={t("Port")}
              style="width:80px"
              disabled={locked}
              value={port ?? status.port}
              oninput={(n) => (port = n)}
            />
          </label>
          <button
            type="button"
            class="tia-btn"
            disabled={locked || port === null || port === status.port}
            onclick={async () => {
              if (port !== null && (await mcp.setPort(port))) port = null;
            }}>{t("Zmień port")}</button
          >
          {#if status.running}
            <span class="tia-badge run">{t("DZIAŁA :{0}", status.port)}</span>
            <button type="button" class="tia-btn tia-btn-stop" disabled={mcp.busy} onclick={mcp.stop}
              >{t("Zatrzymaj serwer")}</button
            >
          {:else}
            <span class="tia-badge stop">{t("WYŁĄCZONY")}</span>
            <button
              type="button"
              class="tia-btn tia-btn-run"
              disabled={mcp.busy || status.clients.length === 0}
              onclick={mcp.start}>{t("Uruchom serwer")}</button
            >
          {/if}
          <code>{status.url}</code>
        </div>
        {#if status.last_error && status.last_error !== mcp.error}
          <p class="mcp-bad">{status.last_error}</p>
        {/if}
        <p class="mcp-note">
          {#if status.read_only}
            {t("Konfiguracja pochodzi z pliku {0} (PLC_INDUSTRIAL_MCP_CONFIG), więc tutaj można ją tylko obejrzeć.", status.config_path)}
          {:else if status.clients.length === 0}
            {t("Najpierw dodaj klienta w punkcie 2.")}
          {:else}
            {t("Po każdym starcie aplikacji serwer jest wyłączony. Zmiana portu wymaga zmiany adresu także w kliencie.")}
          {/if}
        </p>
      {:else}
        <p class="mcp-note">{t("Stan serwera jest dostępny tylko w aplikacji desktopowej.")}</p>
      {/if}
    </section>

    <section class="mcp-card">
      <h3>{t("2. Klienci")}</h3>
      {#if created}
        <div class="mcp-token" role="status">
          <strong>{t("Klient „{0}” jest gotowy.", created.id)}</strong> {t("Token pokazuje się tylko teraz. Pobierz instrukcję albo skopiuj polecenie, zanim zamkniesz ten panel.")}
          <div class="mcp-row">
            <button type="button" class="tia-btn tia-btn-primary" onclick={() => saveInstruction(created)}
              >{t("⬇ Pobierz instrukcję (Claude, Codex)")}</button
            >
            <button
              type="button"
              class="tia-btn"
              onclick={() => downloadText("plc-sim.mcp.json", mcpJson(created))}
              >{t("⬇ Pobierz plik .mcp.json")}</button
            >
            <button
              type="button"
              class="tia-btn"
              onclick={() => copy("command", claudeCommand(created))}
              >{copied === "command" ? t("✓ Skopiowano") : t("Kopiuj polecenie dla Claude Code")}</button
            >
            <button
              type="button"
              class="tia-btn"
              onclick={() => copy("token", created.token ?? "")}
              >{copied === "token" ? t("✓ Skopiowano") : t("Kopiuj token")}</button
            >
            <button type="button" class="tia-btn" onclick={() => (mcp.created = null)}>{t("Zamknij")}</button>
          </div>
          <code class="mcp-command">{claudeCommand(created)}</code>
          <span class="mcp-note">
            {t("Jeśli plc-sim jest już w Claude Code, najpierw wykonaj:")}
            <code>{CLAUDE_REMOVE}</code>
          </span>
        </div>
      {/if}

      {#if status && status.clients.length > 0}
        <table class="tia-table">
          <thead>
            <tr><th>{t("Nazwa")}</th><th>{t("Dostęp")}</th><th>{t("Ważny do")}</th><th style="width:290px"></th></tr>
          </thead>
          <tbody>
            {#each status.clients as client (client.id)}
              <tr>
                <td><code>{client.id}</code></td>
                <td title={client.tags.join(", ")}>{scopeText(client)}</td>
                <td>
                  {client.expires_at.slice(0, 10)}
                  {#if client.expired}<span class="tia-badge fault">{t("PO TERMINIE")}</span>{/if}
                </td>
                <td>
                  <div class="mcp-row">
                    <button
                      type="button"
                      class="tia-btn"
                      title={t("Bez tokenu, jeśli jego panel jest już zamknięty")}
                      onclick={() =>
                        saveInstruction(
                          access(client, mcp.created?.id === client.id ? mcp.created.token : null),
                        )}>{t("⬇ Instrukcja")}</button
                    >
                    {#if removing === client.id}
                      <button
                        type="button"
                        class="tia-btn tia-btn-stop"
                        disabled={locked}
                        onclick={async () => {
                          removing = null;
                          await mcp.remove(client.id);
                        }}>{t("Usuń dostęp")}</button
                      >
                      <button type="button" class="tia-btn" onclick={() => (removing = null)}>{t("Anuluj")}</button>
                    {:else}
                      <button
                        type="button"
                        class="tia-btn"
                        disabled={locked}
                        onclick={() => (removing = client.id)}>{t("Usuń")}</button
                      >
                    {/if}
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}

      {#if status && !status.read_only}
        <form
          onsubmit={(e) => {
            e.preventDefault();
            if (canAdd) void add();
          }}
        >
          <div class="mcp-row">
            <label>
              {t("Nazwa")}
              <input bind:value={name} use:onlyAllowed={CLIENT_NAME_RULE} maxlength="32" placeholder={t("np. claude")} style="width:130px" />
            </label>
            <label>
              {t("Dostęp")}
              <select bind:value={role}>
                <option value="engineer">{t("Programowanie (za Twoją zgodą)")}</option>
                <option value="operator">{t("Pełny dostęp: także sterowanie symulacją")}</option>
                <option value="viewer">{t("Odczyt tagów")}</option>
                <option value="health">{t("Tylko stan symulatora")}</option>
              </select>
            </label>
            {#if role === "viewer"}
              <label>
                {t("Tagi")}
                <select
                  value={allTags ? "all" : "some"}
                  onchange={(e) => (allTags = e.currentTarget.value === "all")}
                >
                  <option value="all">{t("Wszystkie")}</option>
                  <option value="some">{t("Wybrane")}</option>
                </select>
              </label>
            {/if}
            <label>
              {t("Ważność")}
              <select bind:value={days}>
                <option value={1}>{t("1 dzień")}</option>
                <option value={30}>{t("30 dni")}</option>
                <option value={90}>{t("90 dni")}</option>
                <option value={365}>{t("1 rok")}</option>
              </select>
            </label>
            <button type="submit" class="tia-btn tia-btn-primary" disabled={!canAdd}>{t("+ Dodaj klienta")}</button>
          </div>
          {#if role === "engineer"}
            <p class="mcp-note">
              {t("Klient widzi cały projekt, także zaimportowany z TIA Portal, i sprawdza program na osobnej kopii. Może proponować program, tagi, wartości początkowe i mapę Modbus. Niczego nie wgra bez kliknięcia „Zastosuj”.")}
            </p>
          {:else if role === "operator"}
            <p class="mcp-note mcp-bad">
              {t("Klient robi to samo co przy programowaniu, a do tego bez pytania uruchamia i zatrzymuje symulację, zapisuje i wymusza wartości oraz zmienia wartości startowe w projekcie S7. Każda zmiana trafia do dziennika audytu. Nie sięga do prawdziwego sterownika, nie zmienia projektu w TIA Portal i nie włącza zapisu Modbus.")}
            </p>
          {/if}
          {#if role === "viewer" && !allTags}
            <div class="mcp-tags">
              {#each plc.symbols as tag (tag.id)}
                <label title={tag.comment}>
                  <input type="checkbox" value={tag.id} bind:group={chosen} />
                  {tag.name} <small>{tag.address_display}</small>
                </label>
              {:else}
                {t("Brak tagów. Dodaj je w widoku PLC tags.")}
              {/each}
            </div>
          {/if}
          {#if name && !nameOk}
            <p class="mcp-bad">{t("Nazwa: od 1 do 32 znaków, małe litery a-z, cyfry, „-” i „_”.")}</p>
          {:else if nameTaken}
            <p class="mcp-bad">{t("Klient o tej nazwie już istnieje.")}</p>
          {/if}
        </form>
      {/if}
    </section>

    <section class="mcp-card">
      <h3>{t("3. Diagnostyka")}</h3>
      <div class="mcp-row">
        <button type="button" class="tia-btn tia-btn-primary" disabled={mcp.busy || !status} onclick={() => mcp.test()}
          >{t("Testuj połączenie")}</button
        >
        <span class="mcp-note">
          {created
            ? t("Test loguje się tokenem klienta „{0}”.", created.id)
            : t("Test z logowaniem działa, dopóki jest otwarty panel nowego klienta z tokenem.")}
        </span>
      </div>
      {#if mcp.checks}
        <table class="tia-table">
          <tbody>
            {#each mcp.checks as check (check.id)}
              <tr>
                <td style="width:100px"
                  ><span class="tia-badge {STATES[check.state].badge}">{STATES[check.state].label}</span></td
                >
                <td>{CHECKS[check.id].label}</td>
                <td>
                  {check.detail}
                  {#if check.state === "fail" || check.state === "warn"}
                    <small>{CHECKS[check.id].help}</small>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}

      {#if decided.length > 0}
        <p class="mcp-note">{t("Ostatnie propozycje w tej sesji:")}</p>
        <table class="tia-table">
          <tbody>
            {#each decided.slice(0, 10) as p (p.id)}
              <tr>
                <td>{p.id}</td><td>{p.title}</td><td>{DECIDED[p.state]}</td><td>{p.note}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}

      {#if status?.running}
        <p class="mcp-note">
          {t("Od uruchomienia serwera: wywołania")} <strong>{status.calls}</strong>{t(", odmowy")}
          <strong>{status.refusals}</strong>{t(". Odmowa BAD_TOKEN bez klienta może pochodzić z testu powyżej.")}
        </p>
        {#if status.recent.length > 0}
          <table class="tia-table">
            <thead><tr><th>{t("Czas")}</th><th>{t("Klient")}</th><th>{t("Narzędzie")}</th><th>{t("Wynik")}</th></tr></thead>
            <tbody>
              {#each status.recent.slice(0, 15) as call}
                <tr>
                  <td>{time(call.at)}</td>
                  <td>{call.client ?? t("bez tokenu")}</td>
                  <td><code>{call.target}</code></td>
                  <td>{call.outcome}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {/if}
    </section>
  </div>
</div>

<style>
  .mcp-body {
    padding: 12px;
    display: grid;
    gap: 12px;
    max-width: 1000px;
    font-size: 12px;
  }
  .mcp-card {
    border: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    padding: 12px;
    border-radius: 2px;
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  .mcp-card h3 {
    margin: 0;
    font-size: 13px;
    color: var(--tia-blue-dark);
  }
  .mcp-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .mcp-note {
    margin: 0;
    color: var(--tia-muted);
  }
  .mcp-bad {
    margin: 4px 0 0;
    color: var(--tia-fault);
  }
  .mcp-token {
    border: 1px solid var(--tia-warn);
    background: var(--amber-soft);
    padding: 10px;
    display: grid;
    gap: 8px;
  }
  .mcp-command {
    overflow-wrap: anywhere;
    user-select: text;
  }
  .mcp-tags {
    margin-top: 8px;
    max-height: 160px;
    overflow: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 4px;
    border: 1px solid var(--tia-border);
    background: var(--bg-card);
    padding: 8px;
  }
</style>
