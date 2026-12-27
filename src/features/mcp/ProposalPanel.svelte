<script lang="ts">
  /**
   * A project that an AI client proposes: the networks as they will look, tags,
   * initial values and the Modbus table. Nothing is loaded before "Zastosuj".
   */
  import { plc } from "../../shared/stores/plc.svelte";
  import { mcp } from "../../shared/stores/mcp.svelte";
  import type { LadderElement, McpProposal } from "../../shared/lib/types";
  import { downloadText } from "../../shared/lib/downloadText";
  import { formatAddress } from "../ladder/lib/addressFormat";
  import LadderNetwork from "../ladder/components/LadderNetwork.svelte";
  import { registerCsv, registerRows, TABLE_NAMES } from "../modbus/registerTable";

  let { proposal }: { proposal: McpProposal } = $props();

  type Tab = "ladder" | "text" | "tags" | "values" | "modbus";
  let tab = $state<Tab | null>(null);
  let note = $state("");
  let failures = $state<string[]>([]);
  let clearMemory = $state(true);

  // A copy, which keeps the labels of the program in the editor out of the preview.
  const tags = $derived([...(proposal.tags ?? plc.symbols)]);
  const registers = $derived(proposal.map ? registerRows(proposal.map, tags) : []);
  const tabs = $derived(
    (
      [
        ["ladder", "Drabinka", proposal.program?.rungs.length ?? 0],
        ["text", "Sieci jako tekst", proposal.networks.length],
        ["tags", "Tagi", proposal.tags?.length ?? 0],
        ["values", "Wartości początkowe", proposal.seeds.length],
        ["modbus", "Mapa Modbus", registers.length],
      ] as [Tab, string, number][]
    ).filter(([id, , count]) => count > 0 || (id === "modbus" && proposal.map !== null)),
  );
  const shown = $derived(tab ?? tabs[0]?.[0]);
  const running = $derived(plc.status?.run_state === "run");
  const changedSince = $derived(
    proposal.program !== null &&
      !!plc.status?.program_hash &&
      plc.status.program_hash !== proposal.base_hash,
  );
  const busy = $derived(mcp.busy || plc.busy || plc.applying);

  /** What applying replaces, so that nobody is surprised. */
  const effects = $derived(
    [
      proposal.program &&
        `zastąpi program „${plc.program.name}”${running ? " i zatrzyma symulację" : ""}`,
      proposal.tags && (proposal.program ? "zastąpi całą tabelę tagów" : "doda lub zmieni tagi"),
      proposal.seeds.length > 0 && "ustawi wartości początkowe",
      proposal.map && "zastąpi mapę Modbus",
    ].filter(Boolean),
  );

  async function apply() {
    failures = [];
    const { title, program, map } = proposal;
    const errors = await mcp.apply(proposal, note, () =>
      plc.applyProject(proposal, program !== null && clearMemory),
    );
    if (errors === null) return;
    failures = errors;
    if (errors.length > 0) return;
    plc.message = `Zastosowano: ${title}. ${program ? "Kliknij ▶ RUN." : ""}`;
    if (program) plc.setView("ladder");
    else if (map) plc.setView("modbus");
  }

  async function reject() {
    if (proposal.state === "applying") await mcp.decide(proposal.id, "release");
    await mcp.decide(proposal.id, "reject", note);
  }

  const label = (_id: string, el?: LadderElement) => (el ? plc.labelForElement(el, tags) : "");
  const nothing = () => {};
</script>

<section class="proposal" aria-label="Propozycja AI">
  <header>
    <div>
      <strong>{proposal.title}</strong>
      <small>
        {proposal.id} · klient „{proposal.client}” · {new Date(proposal.at).toLocaleTimeString()}
      </small>
    </div>
    <span class="tia-badge warn"
      >{plc.applying ? "WGRYWANIE…" : mcp.outdated ? "NIEAKTUALNA" : "CZEKA NA TWOJĄ DECYZJĘ"}</span
    >
  </header>
  <p class="summary">{proposal.summary}</p>
  {#if proposal.program}
    <p>
      Program: <strong>{proposal.program.name}</strong>
      {#if proposal.program.description}<small class="summary">{proposal.program.description}</small>{/if}
    </p>
  {/if}
  {#if proposal.map?.identity_fallback}
    <p class="bad">Mapa Modbus przepuszcza też adresy spoza listy, wprost do pamięci PLC.</p>
  {/if}

  {#if proposal.warnings.length > 0}
    <div class="warnings">
      <strong>Uwagi z kontroli ({proposal.warnings.length})</strong>
      <ul>
        {#each proposal.warnings as w}<li><code>{w.at}</code> {w.message}</li>{/each}
      </ul>
    </div>
  {/if}

  <div class="tabs" role="tablist">
    {#each tabs as [id, name, count] (id)}
      <button
        type="button"
        role="tab"
        aria-selected={shown === id}
        class:active={shown === id}
        onclick={() => (tab = id)}>{name} ({count})</button
      >
    {/each}
    {#if shown === "modbus"}
      <button
        type="button"
        class="tia-btn"
        onclick={() => downloadText(`mapa-modbus-${proposal.id}.csv`, registerCsv(registers))}
        >⬇ Pobierz CSV</button
      >
    {/if}
  </div>

  <div class="preview">
    {#if shown === "ladder" && proposal.program}
      <!-- The editor's own drawing; `inert` keeps clicks and the keyboard out. -->
      <div inert>
        {#each proposal.program.rungs as rung, i (rung.id)}
          <LadderNetwork
            {rung}
            networkNo={i}
            selected={false}
            active={false}
            isElementActive={() => false}
            labelFor={label}
            canMove={() => false}
            onSelect={nothing}
            onSelectBranch={nothing}
            onSelectParallelBranch={nothing}
            onAddParallelBranch={nothing}
            onRemoveParallelBranch={nothing}
            onRemoveParallelGroup={nothing}
            onRemove={nothing}
            onComment={nothing}
            onAddKind={nothing}
            onRemoveElement={nothing}
            onMove={nothing}
            onChangeElement={nothing}
            onAddOrBranch={nothing}
            onRemoveOrBranch={nothing}
            onAddToOrBranch={nothing}
            onRemoveFromOrBranch={nothing}
            onChangeOrElement={nothing}
            onEditElement={nothing}
          />
        {/each}
      </div>
    {:else if shown === "text"}
      <ol start="0">
        {#each proposal.networks as text, i}
          <li>
            {#if proposal.program?.rungs[i]?.comment}<small>{proposal.program.rungs[i].comment}</small>{/if}
            <code>{text}</code>
            {#if proposal.program?.rungs[i]?.enabled === false}<em>(sieć wyłączona)</em>{/if}
          </li>
        {/each}
      </ol>
    {:else if shown === "tags"}
      <table class="tia-table">
        <thead><tr><th>Nazwa</th><th>Adres</th><th>Typ</th><th>Opis</th></tr></thead>
        <tbody>
          {#each proposal.tags ?? [] as t (t.id)}
            <tr><td>{t.name}</td><td>{t.address_display}</td><td>{t.data_type}</td><td>{t.comment}</td></tr>
          {/each}
        </tbody>
      </table>
    {:else if shown === "values"}
      <table class="tia-table">
        <thead><tr><th>Adres</th><th>Tag</th><th>Wartość</th></tr></thead>
        <tbody>
          {#each proposal.seeds as s}
            <tr>
              <td>{formatAddress(s)}</td>
              <td>{tags.find((t) => t.area === s.area && t.index === s.index)?.name ?? ""}</td>
              <td>{s.value}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if shown === "modbus"}
      <table class="tia-table">
        <thead>
          <tr><th>Tabela</th><th>Adres</th><th>SCADA</th><th>PLC</th><th>Tag</th><th>Dostęp</th><th>Opis</th></tr>
        </thead>
        <tbody>
          {#each registers.slice(0, 300) as r}
            <tr>
              <td>{TABLE_NAMES[r.table]}</td><td>{r.address}</td><td>{r.reference}</td><td>{r.plc}</td>
              <td>{r.tag}</td><td>{r.writable ? "odczyt i zapis" : "odczyt"}</td><td>{r.comment}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if registers.length > 300}<p>Pokazano 300 z {registers.length}. Całość jest w pliku CSV.</p>{/if}
    {/if}
  </div>

  {#if mcp.outdated}
    <div class="warnings" role="alert">
      <strong>Tę propozycję zastąpiła nowsza.</strong>
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => mcp.showNext()}
        >Pokaż nowszą</button
      >
    </div>
  {/if}
  {#if changedSince}
    <p class="bad">Program w PLC zmienił się od czasu tej propozycji.</p>
  {/if}
  {#if failures.length > 0}
    <div class="bad" role="alert">
      Nie wszystko się udało. Propozycja nadal czeka:
      <ul>{#each failures as f}<li>{f}</li>{/each}</ul>
    </div>
  {/if}
  <footer>
    <span class="effects">Zastosowanie {effects.join(", ")}.</span>
    {#if proposal.program}
      <label class="effects">
        <input type="checkbox" bind:checked={clearMemory} />
        Wyczyść pamięć przed wgraniem, tak jak w teście AI. Bez tego M, R i MR zachowają stare wartości.
      </label>
    {/if}
    <input bind:value={note} maxlength="300" placeholder="Uwaga dla AI (nieobowiązkowa)" />
    <button type="button" class="tia-btn tia-btn-run" disabled={busy || mcp.outdated} onclick={apply}>✓ Zastosuj</button>
    <button
      type="button"
      class="tia-btn tia-btn-stop"
      disabled={busy || mcp.outdated}
      onclick={reject}>✗ Odrzuć</button
    >
  </footer>
</section>

<style>
  .proposal {
    border: 2px solid var(--tia-warn);
    background: var(--bg-card);
    padding: 12px;
    display: grid;
    gap: 10px;
    min-width: 0;
  }
  header,
  footer,
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  header {
    justify-content: space-between;
  }
  header strong {
    font-size: 14px;
    color: var(--tia-blue-dark);
  }
  small {
    display: block;
    color: var(--tia-muted);
  }
  p,
  ul {
    margin: 0;
  }
  .summary {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .warnings {
    background: var(--amber-soft);
    padding: 8px;
  }
  .warnings ul,
  .bad ul {
    padding-left: 18px;
  }
  .bad {
    color: var(--tia-fault);
  }
  .tabs [role="tab"] {
    border: 1px solid var(--tia-border);
    background: var(--bg-card-2);
    padding: 4px 10px;
    cursor: pointer;
  }
  .tabs .active {
    background: var(--accent);
    color: var(--accent-contrast);
  }
  .preview {
    max-height: 420px;
    overflow: auto;
    border: 1px solid var(--tia-border);
    padding: 6px;
  }
  .preview code {
    overflow-wrap: anywhere;
  }
  .preview li {
    margin-bottom: 6px;
  }
  footer input:not([type="checkbox"]) {
    flex: 1 1 180px;
  }
  .effects {
    flex-basis: 100%;
    color: var(--tia-muted);
  }
</style>
