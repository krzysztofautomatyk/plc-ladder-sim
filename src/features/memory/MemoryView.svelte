<script lang="ts">
  /**
   * Live process-image browser for all PLC memory areas.
   * Row counts follow Memory allocation; values come from the reactive snapshot
   * (compact UI image covers the first COMPACT_* cells — see backend memory.rs).
   */
  import { t } from "../../shared/i18n/index.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { MemArea, PlcSymbol } from "../../shared/types";
  import { collectProgramUsage } from "../../shared/ladder/address/addressUsage";

  /** Cap rows per section so the page stays usable (scroll within allocation). */
  const MAX_SHOW_BITS = 64;
  const MAX_SHOW_WORDS = 64;

  let onlyUsed = $state(false);
  const usage = $derived(collectProgramUsage(plc.programs));

  function symbolFor(area: MemArea, index: number): PlcSymbol | undefined {
    return plc.symbols.find((s) => s.area === area && s.index === index);
  }

  /** Rows shown for one section: allocated head, or the addresses used by the program. */
  function visibleIndexes(
    area: MemArea,
    allocated: number,
    available: number,
    normalLimit: number,
  ): number[] {
    const max = Math.max(0, Math.min(allocated, available));
    if (!onlyUsed) {
      return Array.from({ length: Math.min(normalLimit, max) }, (_, i) => i);
    }
    return (usage.byArea[area] ?? []).filter((i) => i >= 0 && i < max);
  }

  const markers = $derived(
    visibleIndexes("memory_bit", plc.memoryConfig.markers, plc.memory.memory_bits?.length ?? 0, MAX_SHOW_BITS)
  );
  const inputs = $derived(
    visibleIndexes("discrete", plc.memoryConfig.inputs, plc.memory.discrete_inputs?.length ?? 0, MAX_SHOW_BITS)
  );
  const outputs = $derived(
    visibleIndexes("coil", plc.memoryConfig.outputs, plc.memory.coils?.length ?? 0, MAX_SHOW_BITS)
  );
  /** In RUN the program owns Q; otherwise a click forces it. */
  const qForce = $derived(plc.status?.run_state !== "run");

  const registers = $derived(
    visibleIndexes("holding", plc.memoryConfig.data16, plc.memory.holding_registers?.length ?? 0, MAX_SHOW_WORDS)
  );
  const internalRegs = $derived(
    visibleIndexes("memory_word", plc.memoryConfig.internal16, plc.memory.memory_words?.length ?? 0, MAX_SHOW_WORDS)
  );

  /** Normal allocation-based count used by the classic range caption. */
  function normalCount(allocated: number, available: number, limit: number): number {
    return Math.max(0, Math.min(allocated, limit, Math.max(0, available)));
  }

  function rangeNote(prefix: string, allocated: number, shown: number): string {
    if (allocated < 1) return t("none allocated");
    const last = Math.max(0, allocated - 1);
    if (shown < allocated) {
      return t("{0}0–{1}{2} allocated · showing 0–{3}", prefix, prefix, last, shown - 1);
    }
    return `${prefix}0–${prefix}${last}`;
  }

  /** Caption for a section in either all-allocated or only-used mode. */
  function sectionNote(
    prefix: string,
    allocated: number,
    normalShown: number,
    usedShown: number,
  ): string {
    if (!onlyUsed) return rangeNote(prefix, allocated, normalShown);
    if (allocated < 1) return t("none allocated");
    return t("used in program: {0} of {1} allocated", usedShown, allocated);
  }
</script>

<div class="mem-view">
  <div class="tia-page-header">
    <div>
      <h1>{t("Process image")}</h1>
      <p>
        {t("Live I / Q / M / R / MR. Ranges follow")} <strong>{t("Memory allocation")}</strong>{t(". M and MR appear on Modbus only via an explicit Translation Matrix rule (never identity fallback). Use")}
        <strong>{t("Only used in program")}</strong> {t("to hide addresses not referenced by any ladder network.")}
      </p>
    </div>
    <div class="tia-actions">
      <button
        type="button"
        class="tia-btn"
        class:active={onlyUsed}
        aria-pressed={onlyUsed}
        title={t("Pokaż tylko adresy użyte w programie drabinkowym")}
        onclick={() => (onlyUsed = !onlyUsed)}
      >
        {onlyUsed ? t("Show all allocated") : t("Only used in program")}
      </button>
      <button type="button" class="tia-btn" onclick={() => plc.setView("alloc")}>{t("Memory allocation")}</button>
      <button type="button" class="tia-btn" onclick={() => plc.setView("tags")}>{t("PLC tags")}</button>
      <button type="button" class="tia-btn" onclick={() => plc.resetMemory()}>{t("Reset I/O")}</button>
    </div>
  </div>

  <div class="mem-body">
    <section>
      <div class="sec-title">
        {t("Inputs I")} <span>{t("({0} · click = force)", sectionNote("I", plc.memoryConfig.inputs, normalCount(plc.memoryConfig.inputs, plc.memory.discrete_inputs?.length ?? 0, MAX_SHOW_BITS), inputs.length))}</span>
      </div>
      <div class="tia-table-wrap">
        <table class="tia-table">
          <thead>
            <tr>
              <th class="c-addr">{t("Address")}</th>
              <th class="c-name">{t("Name")}</th>
              <th class="c-val">{t("Value")}</th>
              <th>{t("Comment")}</th>
            </tr>
          </thead>
          <tbody>
            {#each inputs as i (i)}
              {@const sym = symbolFor("discrete", i)}
              <tr>
                <td class="c-addr mono">I{i}</td>
                <td class="c-name">{sym?.name ?? ""}</td>
                <td class="c-val">
                  <button
                    type="button"
                    class="bit"
                    class:on={plc.memory.discrete_inputs?.[i]}
                    onclick={() => plc.toggleDiscrete(i)}
                    title={t("Click to force")}
                  >
                    {plc.memory.discrete_inputs?.[i] ? "1" : "0"}
                  </button>
                </td>
                <td class="comment">{sym?.comment ?? ""}</td>
              </tr>
            {/each}
            {#if onlyUsed && inputs.length === 0}
              <tr><td colspan="4" class="empty-row">{t("No inputs used in the program.")}</td></tr>
            {/if}
          </tbody>
        </table>
      </div>
    </section>

    <section>
      <div class="sec-title">
        {t("Outputs Q")} <span>({sectionNote("Q", plc.memoryConfig.outputs, normalCount(plc.memoryConfig.outputs, plc.memory.coils?.length ?? 0, MAX_SHOW_BITS), outputs.length)}{qForce ? t(" · click = force") : ""})</span>
      </div>
      <div class="tia-table-wrap">
        <table class="tia-table">
          <thead>
            <tr>
              <th class="c-addr">{t("Address")}</th>
              <th class="c-name">{t("Name")}</th>
              <th class="c-val">{t("Value")}</th>
              <th>{t("Comment")}</th>
            </tr>
          </thead>
          <tbody>
            {#each outputs as i (i)}
              {@const sym = symbolFor("coil", i)}
              <tr>
                <td class="c-addr mono">Q{i}</td>
                <td class="c-name">{sym?.name ?? ""}</td>
                <td class="c-val">
                  {#if qForce}
                    <button
                      type="button"
                      class="bit"
                      class:on={plc.memory.coils?.[i]}
                      onclick={() => plc.toggleCoil(i)}
                      title={t("Click to force")}
                      aria-label="Q{i}"
                      aria-pressed={plc.memory.coils?.[i] ?? false}
                    >
                      {plc.memory.coils?.[i] ? "1" : "0"}
                    </button>
                  {:else}
                    <span class="bit" class:on={plc.memory.coils?.[i]}>
                      {plc.memory.coils?.[i] ? "1" : "0"}
                    </span>
                  {/if}
                </td>
                <td class="comment">{sym?.comment ?? ""}</td>
              </tr>
            {/each}
            {#if onlyUsed && outputs.length === 0}
              <tr><td colspan="4" class="empty-row">{t("No outputs used in the program.")}</td></tr>
            {/if}
          </tbody>
        </table>
      </div>
    </section>

    <section>
      <div class="sec-title">
        {t("Markers M")} <span>{t("({0} · click = force)", sectionNote("M", plc.memoryConfig.markers, normalCount(plc.memoryConfig.markers, plc.memory.memory_bits?.length ?? 0, MAX_SHOW_BITS), markers.length))}</span>
      </div>
      <div class="tia-table-wrap">
        <table class="tia-table">
          <thead>
            <tr>
              <th class="c-addr">{t("Address")}</th>
              <th class="c-name">{t("Name")}</th>
              <th class="c-val">{t("Value")}</th>
              <th>{t("Comment")}</th>
            </tr>
          </thead>
          <tbody>
            {#each markers as i (i)}
              {@const sym = symbolFor("memory_bit", i)}
              <tr>
                <td class="c-addr mono">M{i}</td>
                <td class="c-name">{sym?.name ?? ""}</td>
                <td class="c-val">
                  <button
                    type="button"
                    class="bit"
                    class:on={plc.memory.memory_bits?.[i]}
                    onclick={() => plc.toggleMemoryBit(i)}
                    title={t("Click to force")}
                  >
                    {plc.memory.memory_bits?.[i] ? "1" : "0"}
                  </button>
                </td>
                <td class="comment">{sym?.comment ?? ""}</td>
              </tr>
            {/each}
            {#if onlyUsed && markers.length === 0}
              <tr><td colspan="4" class="empty-row">{t("No markers used in the program.")}</td></tr>
            {/if}
          </tbody>
        </table>
      </div>
    </section>

    <section>
      <div class="sec-title">
        {t("Holding R")} <span>{t("({0} · edit value)", sectionNote("R", plc.memoryConfig.data16, normalCount(plc.memoryConfig.data16, plc.memory.holding_registers?.length ?? 0, MAX_SHOW_WORDS), registers.length))}</span>
      </div>
      <div class="tia-table-wrap">
        <table class="tia-table">
          <thead>
            <tr>
              <th class="c-addr">{t("Address")}</th>
              <th class="c-name">{t("Name")}</th>
              <th class="c-val">{t("Value")}</th>
              <th>{t("Comment")}</th>
            </tr>
          </thead>
          <tbody>
            {#each registers as i (i)}
              {@const sym = symbolFor("holding", i)}
              <tr>
                <td class="c-addr mono">R{i}</td>
                <td class="c-name">{sym?.name ?? ""}</td>
                <td class="c-val">
                  <NumberInput
                    class="reg-input"
                    max={65535}
                    label="R{i}"
                    value={plc.memory.holding_registers?.[i] ?? 0}
                    onchange={(n) => void plc.setHolding(i, n)}
                  />
                </td>
                <td class="comment">{sym?.comment ?? ""}</td>
              </tr>
            {/each}
            {#if onlyUsed && registers.length === 0}
              <tr><td colspan="4" class="empty-row">{t("No holding registers used in the program.")}</td></tr>
            {/if}
          </tbody>
        </table>
      </div>
      <p class="bank-note">
        {t("Engine banks (not in this table head): timer ET/Q at R2048+, counter CV/Q at R3072+.")}
      </p>
    </section>

    <section>
      <div class="sec-title">
        {t("Internal MR")} <span>{t("({0} · edit value)", sectionNote("MR", plc.memoryConfig.internal16, normalCount(plc.memoryConfig.internal16, plc.memory.memory_words?.length ?? 0, MAX_SHOW_WORDS), internalRegs.length))}</span>
      </div>
      <div class="tia-table-wrap">
        <table class="tia-table">
          <thead>
            <tr>
              <th class="c-addr">{t("Address")}</th>
              <th class="c-name">{t("Name")}</th>
              <th class="c-val">{t("Value")}</th>
              <th>{t("Comment")}</th>
            </tr>
          </thead>
          <tbody>
            {#each internalRegs as i (i)}
              {@const sym = symbolFor("memory_word", i)}
              <tr>
                <td class="c-addr mono">{t("MR{0}", i)}</td>
                <td class="c-name">{sym?.name ?? ""}</td>
                <td class="c-val">
                  <NumberInput
                    class="reg-input"
                    max={65535}
                    label={t("MR{0}", i)}
                    value={plc.memory.memory_words?.[i] ?? 0}
                    onchange={(n) => void plc.setMemoryWord(i, n)}
                  />
                </td>
                <td class="comment">{sym?.comment ?? ""}</td>
              </tr>
            {/each}
            {#if onlyUsed && internalRegs.length === 0}
              <tr><td colspan="4" class="empty-row">{t("No internal registers used in the program.")}</td></tr>
            {/if}
          </tbody>
        </table>
      </div>
    </section>
  </div>
</div>

<style>
  .mem-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--tia-paper);
  }
  .mem-body {
    flex: 1;
    overflow: auto;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    padding: 10px;
    align-items: start;
  }
  @media (max-width: 900px) {
    .mem-body {
      grid-template-columns: 1fr;
    }
  }
  .sec-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--tia-blue-dark);
    padding: 4px 2px;
  }
  .sec-title span {
    font-weight: 400;
    color: var(--tia-muted);
  }
  .mono {
    font-family: var(--font-mono);
  }
  .c-addr {
    width: 68px;
    white-space: nowrap;
  }
  .c-name {
    width: 120px;
  }
  .c-val {
    width: 76px;
    text-align: center;
  }
  .comment {
    color: var(--tia-muted);
  }
  .bit {
    display: inline-block;
    width: 44px;
    padding: 2px 0;
    border: 1px solid var(--tia-border);
    border-radius: 3px;
    background: var(--bg-card-2);
    font-family: var(--font-mono);
    font-size: inherit;
    font-weight: 700;
    cursor: default;
    text-align: center;
  }
  button.bit {
    cursor: pointer;
  }
  .bit.on {
    background: var(--green);
    color: var(--accent-contrast);
    border-color: var(--tia-online);
  }
  .mem-body :global(.reg-input) {
    width: 68px;
    text-align: right;
    font-family: var(--font-mono);
    border: 1px solid var(--tia-border);
    border-radius: 3px;
    padding: 1px 4px;
    background: var(--bg-card);
  }
  .bank-note {
    margin: 6px 2px 0;
    font-size: 10px;
    color: var(--tia-muted);
  }
  .empty-row {
    text-align: center;
    font-size: 11px;
    color: var(--tia-muted);
  }
  .tia-btn.active {
    background: var(--accent);
    border-color: var(--accent-hover);
    color: var(--accent-contrast);
  }
</style>
