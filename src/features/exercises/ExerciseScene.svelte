<script lang="ts">
  /** The machine of the exercise: its inputs are pressed here, and its outputs move. */
  import { t } from "../../shared/i18n/index.svelte";
  import { parseVarString } from "../../shared/ladder/address/addressFormat";
  import { readMemoryValue } from "../../shared/ladder/memoryRead";
  import { plc } from "../../shared/stores/plc.svelte";
  import { said, type Exercise } from "./exercises.svelte";
  import { sceneOf, topOf, type Placed } from "./scenes";

  let { exercise }: { exercise: Exercise } = $props();
  const parts = $derived(sceneOf(exercise));
  const place = (p: Placed) => parseVarString(p.address, "plc_sim")!.address;
  const value = (p: Placed) => readMemoryValue(plc.memory, place(p));
  const about = (p: Placed) => said(exercise.tags.find((tag) => tag.address === p.address)!.comment);

  const press = (p: Placed, on: boolean) => plc.setDiscreteValue(place(p).index, on !== p.rest);
  /** A button is held; it must not stay down when the pointer or the focus goes away. */
  let held = $state("");
  function down(p: Placed) {
    if (held) return;
    held = p.address;
    void press(p, true);
  }
  function up(p: Placed) {
    if (held !== p.address) return;
    held = "";
    void press(p, false);
  }
  const isKey = (e: KeyboardEvent) => e.key === "Enter" || e.key === " ";
</script>

{#snippet drawing(p: Placed, on: boolean, share: number)}
  <svg viewBox="0 0 64 48" width="64" height="48" aria-hidden="true" class:on>
    {#if p.part === "motor" || p.part === "pump" || p.part === "fan"}
      <circle cx="32" cy="24" r="19" class="body" />
      <g class="turn">
        {#if p.part === "fan"}<path d="M32 24c-3-14 9-14 6-2c12-3 12 9 0 6c3 12-9 12-6 0c-12 3-12-9 0-4z" class="mark" />
        {:else if p.part === "pump"}<path d="M22 14L48 24L22 34z" class="mark" />
        {:else}<path d="M24 32V16l8 10l8-10v16" class="line" />{/if}
      </g>
    {:else if p.part === "belt"}
      <rect x="4" y="18" width="56" height="14" rx="7" class="body" />
      <g class="move"><path d="M12 25h6M26 25h6M40 25h6" class="line" /></g>
      <circle cx="11" cy="25" r="3" class="mark" /><circle cx="53" cy="25" r="3" class="mark" />
    {:else if p.part === "valve"}
      <path d="M10 14L54 38V14L10 38z" class="body" /><path d="M32 26V8M24 8h16" class="line" />
    {:else if p.part === "horn"}
      <path d="M10 19h10l16-11v32L20 29H10z" class="body" />{#if on}<path d="M42 16q6 8 0 16M48 11q10 13 0 26" class="line" />{/if}
    {:else if p.part === "cylinder"}
      <rect x="4" y="16" width="32" height="16" class="body" /><path d="M{on ? 36 : 14} 24h{on ? 20 : 18}M{on ? 56 : 32} 15v18" class="line thick" />
    {:else if p.part === "door"}
      <rect x="14" y="4" width="36" height="40" class="body" /><path d={on ? "M14 4l14 6v30l-14 4z" : "M14 4h36v40H14z"} class="mark" />
    {:else if p.part === "tank"}
      <rect x="14" y="4" width="36" height="40" class="body" /><rect x="15" y={43 - 38 * share} width="34" height={38 * share} fill="#4589ff" />
    {:else if p.part === "gauge"}
      <path d="M8 38a24 24 0 0 1 48 0" class="line" /><path d="M32 38L{32 - 20 * Math.cos(Math.PI * share)} {38 - 20 * Math.sin(Math.PI * share)}" class="line thick" /><circle cx="32" cy="38" r="3" class="mark" />
    {:else if p.part === "sensor"}
      <rect x="8" y="16" width="26" height="16" class="body" /><circle cx="42" cy="24" r="6" fill={on ? "#24a148" : "none"} class="line" />
    {:else if p.part === "button"}
      <rect x="14" y="30" width="36" height="12" class="body" /><rect x="22" y={on ? 25 : 18} width="20" height={on ? 5 : 12} fill={p.rest ? "#da1e28" : "#24a148"} />
    {:else if p.part === "switch"}
      <rect x="12" y="14" width="40" height="20" rx="10" class="body" /><circle cx={on ? 42 : 22} cy="24" r="8" class="mark" />
    {:else if p.part === "lamp"}
      <circle cx="32" cy="22" r="15" fill={on ? p.color : "none"} class="line" /><path d="M24 40h16" class="line thick" />
    {/if}
  </svg>
{/snippet}

<div class="scene" role="group" aria-label={t("Maszyna ćwiczenia")}>
  {#each parts as p (p.address)}
    {@const now = value(p)}
    {@const on = now !== 0}
    {@const top = topOf(exercise, p.address)}
    <div class="part" class:mine={p.input}>
      {#if p.input && p.address.startsWith("R")}
        {@render drawing(p, on, Math.min(1, now / top))}
        <input
          type="range"
          min="0"
          max={top}
          step={Math.max(1, Math.round(top / 100))}
          value={now}
          aria-label="{p.name}: {about(p)}"
          oninput={(e) => void plc.setHolding(place(p).index, e.currentTarget.valueAsNumber)}
        />
      {:else if p.input && p.part === "button"}
        <button
          type="button"
          title={about(p)}
          aria-label="{p.name}: {about(p)}"
          aria-pressed={held === p.address}
          onpointerdown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            down(p);
          }}
          onpointerup={() => up(p)}
          onpointercancel={() => up(p)}
          onblur={() => up(p)}
          onkeydown={(e) => {
            if (!isKey(e)) return;
            e.preventDefault();
            if (!e.repeat) down(p);
          }}
          onkeyup={(e) => isKey(e) && up(p)}>{@render drawing(p, on !== p.rest, 0)}</button
        >
      {:else if p.input}
        <button type="button" title={about(p)} role="switch" aria-checked={on} aria-label="{p.name}: {about(p)}" onclick={() => void plc.setDiscreteValue(place(p).index, !on)}
          >{@render drawing(p, on, 0)}</button
        >
      {:else}
        <span role="img" aria-label="{p.name}: {p.address.startsWith('R') ? now : on ? t('załączone') : t('wyłączone')}" title={about(p)}>{@render drawing(p, on, Math.min(1, now / top))}</span>
      {/if}
      <small>{p.name} <code>{p.address}{p.address.startsWith("R") ? ` = ${now}` : ""}</code></small>
    </div>
  {/each}
  {#if plc.status?.run_state !== "run"}<p>{t("Uruchom PLC, aby maszyna ruszyła.")}</p>{/if}
</div>

<style>
  .scene {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    align-items: end;
    margin-top: 8px;
    padding: 8px 12px;
    border: 1px solid var(--border);
    background: var(--bg-card-2);
  }
  .part {
    display: grid;
    justify-items: center;
    gap: 2px;
    min-width: 76px;
  }
  button {
    padding: 0;
    border: 1px solid var(--border-strong);
    background: var(--bg-card);
    touch-action: none;
  }
  button:hover {
    border-color: var(--accent);
  }
  input {
    width: 110px;
  }
  small {
    color: var(--text-muted);
  }
  p {
    margin: 0;
    color: var(--text-muted);
    font-size: 12px;
  }
  svg {
    display: block;
  }
  .body {
    fill: var(--bg-active);
    stroke: var(--border-strong);
    stroke-width: 1.5;
  }
  .on > .body {
    fill: var(--green-soft);
    stroke: var(--green-text);
  }
  .mark {
    fill: var(--text);
  }
  .line {
    fill: none;
    stroke: var(--text);
    stroke-width: 2;
  }
  .thick {
    stroke-width: 4;
  }
  .on .turn {
    transform-origin: 32px 24px;
    animation: turn 1.2s linear infinite;
  }
  .on .move {
    animation: move 0.6s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes move {
    to {
      transform: translateX(14px);
    }
  }
</style>
