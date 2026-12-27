<script lang="ts">
  /** Edit ordered program calls of one program unit (cycle/bad-call validation live). */
  import { plc } from "../../../shared/stores/plc.svelte";
  import Icon from "../../../shared/components/Icon.svelte";
  import { validateProgramGraph } from "../../../shared/lib/projectPrograms";

  interface Props {
    programId: string;
    onClose: () => void;
  }
  let { programId, onClose }: Props = $props();

  const unit = $derived(plc.programs.find((p) => p.id === programId) ?? null);
  const candidates = $derived(
    plc.programs.filter((p) => p.kind === "program"),
  );
  const graph = $derived(validateProgramGraph(plc.programs, plc.mainProgramId));
  const errors = $derived(
    unit
      ? graph.errors.filter(
          (e) =>
            e.includes(unit.name) ||
            (e.startsWith("Cyclic call") && (e.includes(` ${unit.name} `) || e.endsWith(` ${unit.name}`) || e.includes(`→ ${unit.name}`))),
        )
      : [],
  );

  function toggle(targetId: string) {
    if (!unit) return;
    if (unit.calls.includes(targetId)) plc.removeProgramCall(unit.id, targetId);
    else plc.addProgramCall(unit.id, targetId);
  }

  let closeEl = $state<HTMLButtonElement | null>(null);
  $effect(() => {
    closeEl?.focus();
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
/>

<div
  class="modal-backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="modal-card calls-dialog" role="dialog" aria-modal="true" aria-labelledby="calls-title">
    <header class="force-hdr">
      <h3 id="calls-title">Program calls — {unit?.name ?? "Program"}</h3>
      <button
        type="button"
        class="force-x"
        title="Close"
        aria-label="Close"
        bind:this={closeEl}
        onclick={onClose}
      >
        <Icon name="x" size={15} />
      </button>
    </header>
    <div class="force-body calls-body">
      <p class="calls-hint">
        Called programs run after this program's own networks, in the order selected. Missing
        targets, repeated calls and cycles are detected and shown below.
      </p>
      <div class="call-picks">
        {#each candidates as p (p.id)}
          {@const selected = unit?.calls.includes(p.id) ?? false}
          {@const order = unit ? unit.calls.indexOf(p.id) + 1 : 0}
          <button
            type="button"
            class="call-pick"
            class:selected
            aria-pressed={selected}
            onclick={() => toggle(p.id)}
          >
            <span class="pick-check">{selected ? (order > 0 ? order : "✓") : ""}</span>
            <span class="pick-body">
              <strong>{p.name}{p.id === unit?.id ? " (this program)" : ""}</strong>
              <small>{p.program.rungs.length} networks · {p.calls.length} calls</small>
            </span>
            {#if p.kind === "main"}
              <span class="pick-badge error">cannot call Main</span>
            {/if}
          </button>
        {/each}
      </div>
      {#if errors.length}
        <div class="call-errors" role="alert">
          <div class="err-title"><Icon name="warning" size={14} /> Invalid call graph</div>
          <ul>
            {#each errors as err}
              <li>{err}</li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>
    <footer class="force-ftr">
      <span class="calls-count">
        {#if unit}{unit.calls.length} call{unit.calls.length === 1 ? "" : "s"}{/if}
      </span>
      <button type="button" class="tia-btn tia-btn-primary" onclick={onClose}>Done</button>
    </footer>
  </div>
</div>

<style>
  .calls-dialog {
    width: min(500px, calc(100vw - 32px));
  }
  .calls-body {
    gap: 10px;
  }
  .calls-hint {
    margin: 0;
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.45;
  }
  .call-picks {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 320px;
    overflow: auto;
    padding: 2px;
  }
  .call-pick {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 9px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    background: var(--bg-card);
    text-align: left;
    color: var(--text);
  }
  .call-pick:hover {
    background: var(--bg-hover);
  }
  .call-pick.selected {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
    background: var(--accent-soft);
  }
  .pick-check {
    display: inline-grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 1px solid var(--border-strong);
    border-radius: 5px;
    background: var(--bg-input);
    font-family: var(--font-mono);
    font-size: 10.5px;
    font-weight: 700;
    color: var(--accent-text);
    flex-shrink: 0;
  }
  .call-pick.selected .pick-check {
    border-color: var(--accent);
    background: var(--accent);
    color: #fff;
  }
  .pick-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .pick-body strong {
    font-size: 12px;
    color: var(--text-strong);
  }
  .pick-body small {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .pick-badge {
    font-size: 9.5px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 4px;
  }
  .pick-badge.error {
    background: var(--red-soft);
    color: var(--red-text);
  }
  .call-errors {
    padding: 9px 11px;
    border-radius: 8px;
    border: 1px solid color-mix(in srgb, var(--red) 45%, var(--border));
    background: var(--red-soft);
    color: var(--red-text);
    font-size: 11.5px;
  }
  .err-title {
    display: flex;
    align-items: center;
    gap: 5px;
    font-weight: 700;
  }
  .call-errors ul {
    margin: 4px 0 0;
    padding-left: 18px;
  }
  .calls-count {
    margin-right: auto;
    font-size: 11px;
    color: var(--text-muted);
    align-self: center;
  }
</style>
