<script lang="ts">
  /**
   * Classic ladder instruction toolbar (icon strip) — insert into the selected
   * network / OR branch. Mirrors the palette but as a horizontal quick-insert bar.
   */
  import type { PaletteKind } from "../../../shared/lib/types";
  import type { ElementType } from "../elements/_shared/types";
  import { getRegistryEntry } from "../elements";
  import { shortcutFor } from "../lib/shortcuts";

  interface Props {
    onInsert: (kind: PaletteKind) => void;
    onInsertParallel: () => void;
    onAddNetwork: () => void;
    onDeleteNetwork: () => void;
  }
  let { onInsert, onInsertParallel, onAddNetwork, onDeleteNetwork }: Props = $props();

  const bitTools: ElementType[] = [
    "contact_no",
    "contact_nc",
    "contact_rising",
    "contact_falling",
    "coil",
    "coil_negated",
    "coil_set",
    "coil_reset",
    "wire",
  ];
  const fbTools: { kind: ElementType; label: string }[] = [
    { kind: "ton", label: "TON" },
    { kind: "tof", label: "TOF" },
    { kind: "rto", label: "RTO" },
    { kind: "ctu", label: "CTU" },
    { kind: "ctd", label: "CTD" },
    { kind: "math", label: "MATH" },
    { kind: "move", label: "MOVE" },
    { kind: "compare", label: "CMP" },
  ];

  const stroke = {
    strokeIn: "var(--text-muted)",
    strokeOut: "var(--text-muted)",
    strokeBody: "var(--text-muted)",
    fillCoil: "none" as string | undefined,
    sw: 1.6,
  };
</script>

<div class="ins-bar">
  <div class="grp">
    {#each bitTools as kind}
      {@const entry = getRegistryEntry(kind)}
      {@const Glyph = entry.Glyph}
      {@const preview = entry.def.create()}
      {@const key = shortcutFor(kind)}
      <button
        type="button"
        class="tool"
        title={`${entry.def.label}${key ? ` — key: ${key}` : ""}`}
        onclick={() => onInsert(kind)}
      >
        <span class="g" class:wire={kind === "wire"}>
          <Glyph
            element={preview}
            strokeIn={stroke.strokeIn}
            strokeOut={stroke.strokeOut}
            strokeBody={stroke.strokeBody}
            fillCoil={stroke.fillCoil}
            sw={stroke.sw}
            active={false}
          />
        </span>
        {#if key}<kbd>{key}</kbd>{/if}
      </button>
    {/each}
  </div>

  <button
    type="button"
    class="tool or-tool"
    title="Add a leading parallel OR branch (seal-in) — key: o"
    onclick={() => onInsert("or_branch")}
  >
    <span class="or-ico">⟇</span>
    <span class="or-lbl">OR branch</span>
    <kbd>o</kbd>
  </button>

  <button
    type="button"
    class="tool or-tool"
    title="Insert an inline parallel block anywhere in the rung"
    onclick={() => onInsertParallel()}
  >
    <span class="or-ico">▚</span>
    <span class="or-lbl">Parallel</span>
  </button>

  <div class="grp fb">
    {#each fbTools as t}
      <button
        type="button"
        class="tool txt"
        title={getRegistryEntry(t.kind).def.label}
        onclick={() => onInsert(t.kind)}>{t.label}</button
      >
    {/each}
  </div>

  <div class="spacer"></div>

  <button type="button" class="tool net" title="Insert new network" onclick={onAddNetwork}
    >＋ Network</button
  >
  <button
    type="button"
    class="tool net danger"
    title="Delete selected network"
    onclick={onDeleteNetwork}>🗑 Network</button
  >
</div>

<style>
  .ins-bar {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    gap: 3px;
    padding: 4px 8px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    z-index: 6;
    box-shadow: var(--shadow-sm);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .ins-bar::-webkit-scrollbar {
    display: none;
  }
  .grp {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 4px;
    border-left: 1px solid var(--border-subtle);
  }
  .grp.fb {
    flex-wrap: nowrap;
  }
  .grp {
    flex-shrink: 0;
  }
  .tool {
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    border-radius: 3px;
    padding: 2px 5px;
    min-height: 30px;
    cursor: pointer;
    color: var(--text);
  }
  .tool:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .tool:active {
    background: var(--bg-active);
  }
  .g {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 24px;
    overflow: hidden;
    transform: scale(0.66);
    transform-origin: center;
  }
  .g.wire {
    width: 22px;
  }
  kbd {
    font-family: var(--font-mono);
    font-size: 9px;
    line-height: 1;
    color: var(--text-muted);
    background: var(--bg-card-2);
    border: 1px solid var(--border-subtle);
    border-bottom-width: 2px;
    border-radius: 3px;
    padding: 1px 3px;
  }
  .or-tool {
    font-size: 11px;
    font-weight: 600;
    color: var(--amber-text);
  }
  .or-ico {
    font-size: 15px;
    line-height: 1;
    color: var(--amber);
  }
  .tool.txt {
    font-size: 11px;
    font-weight: 700;
    font-family: var(--font-mono);
    color: var(--accent-text);
    min-width: 40px;
    justify-content: center;
  }
  .tool.net {
    font-size: 11px;
    font-weight: 600;
  }
  .tool.danger {
    color: var(--red-text);
  }
  .tool.danger:hover {
    border-color: var(--red-text);
    background: var(--red-soft);
  }
  .spacer {
    flex: 1 1 auto;
  }
</style>
