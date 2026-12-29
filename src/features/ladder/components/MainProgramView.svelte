<script lang="ts">
  /** Main entry point: ordered calls to real PLC programs (no call code). */
  import { t } from "../../../shared/i18n/index.svelte";
  import { plc } from "../../../shared/stores/plc.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { validateProgramGraph } from "../../../shared/project/projectPrograms";

  let targetId = $state("");

  const main = $derived(plc.mainProgram);
  const programs = $derived(plc.programs);
  const graph = $derived(validateProgramGraph(plc.programs, plc.mainProgramId, plc.controller === "siemens"));
  const byId = $derived(new Map(programs.map((p) => [p.id, p] as const)));
  const callable = $derived(
    programs.filter(
      (p) =>
        p.kind === "program" &&
        p.id !== plc.activeProgramId,
    ),
  );
  const available = $derived(
    callable.filter((p) => !main.calls.includes(p.id)),
  );

  $effect(() => {
    if (!available.some((p) => p.id === targetId)) {
      targetId = available[0]?.id ?? "";
    }
  });

  function addCall() {
    if (!targetId) return;
    plc.addProgramCall(main.id, targetId);
    const next = available.find((p) => p.id !== targetId);
    targetId = next?.id ?? "";
  }

  function callError(programId: string, index: number): string {
    for (const err of graph.errors) {
      const p = byId.get(programId);
      if (!p) continue;
      if (
        err.includes(`"${p.name}"`) ||
        err.includes(`${main.name} calls`) ||
        err.includes(`${main.name} cannot call`)
      ) {
        return err;
      }
      if (err.startsWith("Cyclic call") && index >= 0) return err;
    }
    return "";
  }
</script>

<div class="main-view">
  <header class="main-head">
    <div class="main-title">
      <span class="entry-badge"><Icon name="play" size={11} /> {t("ENTRY POINT")}</span>
      <h1>{t("Main")}</h1>
      <p>
        {t("Mandatory project entry point. Runs its called programs in order on every scan — add, remove and reorder real PLC programs below.")}
      </p>
    </div>
    <button type="button" class="tia-btn tia-btn-primary" onclick={() => plc.addProgram()}>
      <Icon name="plus" size={14} /> {t("New PLC program")}
    </button>
  </header>

  <div class="main-scroll">
    {#if graph.errors.length}
      <div class="graph-errors" role="alert">
        <div class="graph-errors-title">
          <Icon name="warning" size={15} /> {t("Program call graph needs attention")}
        </div>
        <ul>
          {#each graph.errors as err}
            <li>{err}</li>
          {/each}
        </ul>
      </div>
    {/if}

    <section class="call-card">
      <header class="call-card-head">
        <div>
          <h2>{t("Program execution order")}</h2>
          <p>{t("Each program runs once per scan in this order. Main itself is fixed and cannot be removed.")}</p>
        </div>
        <div class="call-add">
          <select
            aria-label={t("Program to call")}
            bind:value={targetId}
            disabled={available.length === 0}
          >
            {#if available.length === 0}
              <option value="">{t("No programs available")}</option>
            {:else}
              {#each available as p (p.id)}
                <option value={p.id}>{p.name}</option>
              {/each}
            {/if}
          </select>
          <button
            type="button"
            class="tia-btn"
            disabled={!targetId || available.length === 0}
            onclick={addCall}
          >
            <Icon name="plus" size={14} /> {t("Add call")}
          </button>
        </div>
      </header>

      {#if main.calls.length === 0}
        <div class="calls-empty">
          <Icon name="layers" size={24} />
          <strong>{t("No programs called yet")}</strong>
          <p>{t("Add a PLC program call so the scan executes real ladder logic.")}</p>
        </div>
      {:else}
        <ol class="call-list">
          {#each main.calls as target, index (target + index)}
            {@const unit = byId.get(target)}
            <li class="call-row" class:invalid={!unit || graph.invalid.has(target)}>
              <span class="call-index">{index + 1}</span>
              <span class="call-drag" aria-hidden="true">⋮⋮</span>
              <div class="call-main">
                {#if unit}
                  <button
                    type="button"
                    class="call-name"
                    title={t("Open {0}", unit.name)}
                    onclick={() => plc.selectProgram(unit.id)}
                  >
                    <Icon name="layers" size={15} /> {unit.name}
                  </button>
                  <span class="call-meta">
                    {t("{0} network{1}", unit.program.rungs.length, unit.program.rungs.length === 1 ? "" : "s")}
                    {#if unit.description} · {unit.description}{/if}
                  </span>
                {:else}
                  <span class="call-name missing">
                    <Icon name="warning" size={15} /> {t("Missing program “{0}”", target)}
                  </span>
                  <span class="call-meta">{t("This call target no longer exists")}</span>
                {/if}
                {#if callError(target, index)}
                  <span class="call-err">{callError(target, index)}</span>
                {/if}
              </div>
              <div class="call-actions">
                <button
                  type="button"
                  class="icon-btn"
                  title={t("Move call earlier")}
                  aria-label={t("Move call earlier")}
                  disabled={index === 0}
                  onclick={() => plc.moveProgramCall(main.id, target, -1)}
                >
                  <Icon name="arrow-up" size={14} />
                </button>
                <button
                  type="button"
                  class="icon-btn"
                  title={t("Move call later")}
                  aria-label={t("Move call later")}
                  disabled={index === main.calls.length - 1}
                  onclick={() => plc.moveProgramCall(main.id, target, 1)}
                >
                  <Icon name="arrow-down" size={14} />
                </button>
                <button
                  type="button"
                  class="icon-btn danger"
                  title={t("Remove call")}
                  aria-label={t("Remove call {0}", unit?.name ?? target)}
                  onclick={() => plc.removeProgramCall(main.id, target)}
                >
                  <Icon name="x" size={14} />
                </button>
              </div>
            </li>
          {/each}
        </ol>
      {/if}
    </section>

    <section class="project-programs">
      <header>
        <h2>{t("PLC Programs in this project")}</h2>
        <p>{t("Programs share the process image and tags; use Calls… in a program editor to build deeper call trees.")}</p>
      </header>
      <div class="program-cards">
        {#each programs.filter((p) => p.kind === "program") as unit (unit.id)}
          {@const called = main.calls.includes(unit.id) || programs.some((p) => p.id !== main.id && p.calls.includes(unit.id))}
          <button
            type="button"
            class="program-card"
            class:graph-invalid={graph.invalid.has(unit.id)}
            onclick={() => plc.selectProgram(unit.id)}
          >
            <span class="pc-ico"><Icon name="layers" size={18} /></span>
            <span class="pc-text">
              <strong>{unit.name}</strong>
              <small>{t("{0} networks · {1} calls", unit.program.rungs.length, unit.calls.length)}</small>
            </span>
            <span class="pc-state" class:called={called}>{called ? t("CALLED") : t("NOT CALLED")}</span>
          </button>
        {/each}
      </div>
    </section>
  </div>
</div>

<style>
  .main-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-editor);
  }
  .main-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    padding: 16px 20px 14px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }
  .entry-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--green-soft);
    color: var(--green-text);
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    margin-bottom: 6px;
  }
  .main-title h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 750;
    letter-spacing: -0.025em;
    color: var(--text-strong);
  }
  .main-title p {
    margin: 4px 0 0;
    max-width: 660px;
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.45;
  }
  .main-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 16px 20px 28px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 1120px;
    width: 100%;
  }
  .graph-errors {
    padding: 11px 14px;
    border-radius: 9px;
    border: 1px solid color-mix(in srgb, var(--red) 45%, var(--border));
    background: var(--red-soft);
    color: var(--red-text);
  }
  .graph-errors-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 700;
  }
  .graph-errors ul {
    margin: 6px 0 0;
    padding-left: 20px;
    font-size: 11.5px;
    line-height: 1.55;
  }
  .call-card,
  .project-programs {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: var(--shadow-sm);
    overflow: hidden;
  }
  .call-card-head,
  .project-programs > header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 11px 14px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-card-2);
  }
  h2 {
    margin: 0;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-strong);
  }
  .call-card-head p,
  .project-programs header p {
    margin: 2px 0 0;
    font-size: 11px;
    color: var(--text-muted);
  }
  .call-add {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }
  .call-add select {
    min-width: 150px;
  }
  .calls-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 26px 16px;
    color: var(--text-muted);
    font-size: 11.5px;
  }
  .calls-empty strong {
    color: var(--text-strong);
    font-size: 13px;
  }
  .calls-empty p {
    margin: 0;
  }
  .call-list {
    list-style: none;
    margin: 0;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .call-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    background: var(--bg-card);
  }
  .call-row:hover {
    background: var(--bg-hover);
  }
  .call-row.invalid {
    border-color: color-mix(in srgb, var(--red) 55%, var(--border));
    background: var(--red-soft);
  }
  .call-index {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--accent-text);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    flex-shrink: 0;
  }
  .call-drag {
    color: var(--text-faint);
    letter-spacing: -2px;
    font-size: 12px;
    flex-shrink: 0;
  }
  .call-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .call-name {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    padding: 0;
    color: var(--text-strong);
    font-size: 12.5px;
    font-weight: 650;
    text-align: left;
    align-self: flex-start;
  }
  .call-name:hover {
    color: var(--accent);
  }
  .call-name.missing {
    color: var(--red-text);
  }
  .call-meta {
    font-size: 10.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .call-err {
    color: var(--red-text);
    font-size: 10.5px;
    font-weight: 600;
  }
  .call-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }
  .icon-btn {
    display: inline-grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-muted);
    border-radius: 6px;
    padding: 0;
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--bg-active);
    color: var(--text-strong);
    border-color: var(--border);
  }
  .icon-btn.danger:hover:not(:disabled) {
    background: var(--red-soft);
    color: var(--red-text);
  }
  .project-programs > header {
    justify-content: flex-start;
    flex-direction: column;
    gap: 1px;
    align-items: flex-start;
  }
  .program-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 8px;
    padding: 12px;
  }
  .program-card {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--bg-card);
    text-align: left;
    color: var(--text);
  }
  .program-card:hover {
    border-color: var(--accent);
    background: var(--bg-hover);
  }
  .program-card.graph-invalid {
    border-color: var(--red);
  }
  .pc-ico {
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: var(--accent-soft);
    color: var(--accent-text);
    flex-shrink: 0;
  }
  .pc-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .pc-text strong {
    font-size: 12px;
    color: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pc-text small {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .pc-state {
    font-size: 9px;
    font-weight: 800;
    letter-spacing: 0.05em;
    padding: 2px 5px;
    border-radius: 4px;
    color: var(--text-faint);
    background: var(--bg-card-2);
    border: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }
  .pc-state.called {
    color: var(--green-text);
    background: var(--green-soft);
    border-color: color-mix(in srgb, var(--green) 35%, transparent);
  }
</style>
