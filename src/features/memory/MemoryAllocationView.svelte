<script lang="ts">
  /**
   * Memory allocation — size the PLC address spaces (like a classic PLC
   * "Memory Allocation" editor). Each area has a configurable element count,
   * bounded by the physical process-image pool; the resulting address range is
   * shown live. 16- and 32-bit data registers share one R pool (each 32-bit
   * register uses two words). Validated + persisted via the backend.
   */
  import { t } from "../../shared/i18n/index.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { MemoryConfig } from "../../shared/types";
  import { allocationDraft as draft, DEFAULT_ALLOCATION } from "./allocationDraft.svelte";

  type FieldKey = keyof MemoryConfig;
  type Kind = "bit" | "word" | "dword" | "instance";

  interface Row {
    key: FieldKey;
    label: string;
    prefix: string;
    kind: Kind;
    internal: boolean;
    note: string;
  }

  const ROWS: Row[] = [
    { key: "inputs", label: t("Inputs"), prefix: "I", kind: "bit", internal: false, note: t("Discrete inputs (Modbus 1x)") },
    { key: "outputs", label: t("Outputs"), prefix: "Q", kind: "bit", internal: false, note: t("Coils / outputs (Modbus 0x)") },
    { key: "markers", label: t("Markers"), prefix: "M", kind: "bit", internal: true, note: t("Marker bits — Modbus only via explicit matrix rule") },
    { key: "data16", label: t("Data registers 16-bit"), prefix: "R", kind: "word", internal: false, note: t("Holding R (Modbus 4x). User data; avoid R2048+ / R3072+ (T/C banks)") },
    { key: "data32", label: t("Data registers 32-bit (reserved)"), prefix: "RD", kind: "dword", internal: false, note: t("Reserves 2×R words in the pool — RD prefix not yet ladder-addressable") },
    { key: "internal16", label: t("Internal registers"), prefix: "MR", kind: "word", internal: true, note: t("Internal words — Modbus only via explicit matrix rule") },
    { key: "timers", label: t("Timers"), prefix: "T", kind: "instance", internal: true, note: t("TON/TOF/RTO/TP instances → status at R2048+2n") },
    { key: "counters", label: t("Counters"), prefix: "C", kind: "instance", internal: true, note: t("CTU/CTD instances → status at R3072+2n") },
  ];

  $effect(() => {
    draft.sync(plc.memoryConfig);
  });

  const limits = $derived(plc.memoryLimits);
  const poolWords = $derived((draft.values.data16 ?? 0) + 2 * (draft.values.data32 ?? 0));
  const poolOver = $derived(poolWords > plc.registerPool);
  const poolPct = $derived(Math.min(100, Math.round((poolWords / plc.registerPool) * 100)));

  /** R and RD share one pool: what one of them has, the other cannot get. */
  function maxOf(key: FieldKey): number {
    const free = (words: number) => Math.max(0, plc.registerPool - words);
    if (key === "data16") return Math.min(limits.data16, free(2 * (draft.values.data32 ?? 0)));
    if (key === "data32") return Math.min(limits.data32, Math.floor(free(draft.values.data16 ?? 0) / 2));
    return limits[key];
  }

  /** An emptied field is an error too: there is no count to save. */
  function overMax(key: FieldKey): boolean {
    const n = draft.values[key];
    return n === null || n > limits[key] || n < 0;
  }
  const anyError = $derived(ROWS.some((r) => overMax(r.key)) || poolOver);

  function rangeText(r: Row): string {
    const n = draft.values[r.key];
    if (!n || n < 1) return t("— (none allocated)");
    if (r.kind === "dword") {
      const base = draft.values.data16 ?? 0;
      const lastWord = base + 2 * n - 1;
      return `RD0–RD${n - 1}   ·   words R${base}–R${lastWord}`;
    }
    return `${r.prefix}0–${r.prefix}${n - 1}`;
  }

  function reset() {
    draft.values = { ...DEFAULT_ALLOCATION };
  }

  function revert() {
    draft.load(plc.memoryConfig);
  }

  async function save() {
    if (anyError) return;
    await draft.save();
  }

  const dirty = $derived(draft.isDirty());
</script>

<div class="alloc-view">
  <div class="tia-page-header">
    <div>
      <h1>{t("Memory allocation")}</h1>
      <p>{t("Size each address space; the range updates live. 16/32-bit registers share the R pool.")}</p>
    </div>
    <div class="tia-actions">
      <button type="button" class="tia-btn" onclick={reset}>{t("Reset to default")}</button>
      <button type="button" class="tia-btn" onclick={revert} disabled={!dirty}>{t("Revert")}</button>
      <button type="button" class="tia-btn tia-btn-primary" onclick={save} disabled={anyError || !dirty}>
        {t("Save")}
      </button>
    </div>
  </div>

  {#if dirty}
    <p
      role="status"
      style="margin:0;padding:8px 12px;background:var(--amber-soft);font-size:12px;border:1px solid var(--tia-border);border-top:none"
    >
      {t("Unsaved changes: the saved allocation stays in use until you press Save.")}
    </p>
  {/if}

  <div class="alloc-body">
    <section class="alloc-table-wrap">
      <table class="tia-table alloc-table">
        <thead>
          <tr>
            <th>{t("Area")}</th>
            <th class="c-count">{t("Count")}</th>
            <th class="c-max">{t("Max")}</th>
            <th>{t("Range")}</th>
            <th>{t("Description")}</th>
          </tr>
        </thead>
        <tbody>
          {#each ROWS as r (r.key)}
            <tr class:err={overMax(r.key)}>
              <td>
                <span class="prefix">{r.prefix}</span>
                {r.label}
                {#if r.internal}<span class="badge-int" title={t("Not on Modbus identity fallback")}>{t("internal")}</span>{/if}
              </td>
              <td class="c-count">
                <NumberInput
                  max={maxOf(r.key)}
                  label={`${r.label} (${r.prefix})`}
                  hint={r.key === "data16" || r.key === "data32" ? t("R i RD dzielą jedną pulę.") : ""}
                  value={draft.values[r.key]}
                  oninput={(n) => (draft.values[r.key] = n)}
                />
              </td>
              <td class="c-max mono">{maxOf(r.key)}</td>
              <td class="mono range">{rangeText(r)}</td>
              <td class="desc">{r.note}</td>
            </tr>
          {/each}
        </tbody>
      </table>

      <div class="pool" class:err={poolOver}>
        <div class="pool-head">
          <strong>{t("R register pool")}</strong>
          <span class="mono">{poolWords} {t("/ {0} words ({1}%)", plc.registerPool, poolPct)}</span>
        </div>
        <div class="bar"><div class="fill" style="width:{poolPct}%"></div></div>
        {#if poolOver}
          <div class="pool-msg">
            {t("16-bit + 32-bit registers exceed the {0}-word R pool. Reduce", plc.registerPool)}
            <span class="mono">R</span> {t("or")} <span class="mono">{t("RD")}</span>.
          </div>
        {/if}
      </div>

      {#if plc.message}
        <p class="save-msg">{plc.message}</p>
      {/if}
    </section>

    <aside class="alloc-help">
      <h2>{t("Help")}</h2>
      <p>
        {t("Allocate how many elements of each area the program may use. The")} <em>{t("Range")}</em> {t("column shows the valid addresses; addresses outside the allocation are rejected in the ladder editor.")}
      </p>
      <dl>
        <dt><span class="prefix">I</span> {t("Inputs")}</dt>
        <dd>{t("Discrete inputs")} <span class="mono">I0…</span>{t(". Readable on Modbus (1x / FC02).")}</dd>
        <dt><span class="prefix">Q</span> {t("Outputs")}</dt>
        <dd>{t("Coils")} <span class="mono">Q0…</span>{t(". Read/write on Modbus (0x / FC01,05,15).")}</dd>
        <dt><span class="prefix">M</span> {t("Markers")} <span class="badge-int">{t("internal")}</span></dt>
        <dd>{t("Working bits")} <span class="mono">M0…</span>{t(". On Modbus only via Translation Matrix (not identity).")}</dd>
        <dt><span class="prefix">R</span> {t("Data registers 16-bit")}</dt>
        <dd>
          {t("Holding words")} <span class="mono">R0…</span> {t("(Modbus 4x). Engine reserves")}
          <span class="mono">R2048+</span> {t("for timers and")} <span class="mono">R3072+</span> {t("for counters.")}
        </dd>
        <dt><span class="prefix">{t("RD")}</span> {t("Data registers 32-bit (reserved)")}</dt>
        <dd>
          {t("Reserves two R words each in the pool above the 16-bit range. Ladder")} <span class="mono">{t("RD")}</span>
          {t("addressing is not implemented yet — use as pool reservation only.")}
        </dd>
        <dt><span class="prefix">{t("MR")}</span> {t("Internal registers")} <span class="badge-int">{t("internal")}</span></dt>
        <dd>{t("Internal words")} <span class="mono">{t("MR0…")}</span>{t(". On Modbus only via Translation Matrix.")}</dd>
        <dt><span class="prefix">T</span> {t("Timers")}</dt>
        <dd>{t("Instances")} <span class="mono">T0…</span>{t("; status image")} <span class="mono">R2048+2n</span> {t("(ET), next word Q.")}</dd>
        <dt><span class="prefix">C</span> {t("Counters")}</dt>
        <dd>{t("Instances")} <span class="mono">C0…</span>{t("; status image")} <span class="mono">R3072+2n</span> {t("(CV), next word Q.")}</dd>
      </dl>
      <p class="tip">
        {t("The")} <strong>{t("R pool")}</strong> {t("is shared by 16- and 32-bit registers:")}
        <span class="mono">{t("data16 + 2 × data32 ≤ {0}", plc.registerPool)}</span>{t(". Counts are capped at the physical process-image sizes shown in the")} <em>{t("Max")}</em> {t("column.")}
      </p>
    </aside>
  </div>
</div>

<style>
  .alloc-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--tia-paper);
  }
  .alloc-body {
    flex: 1;
    overflow: auto;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 14px;
    padding: 12px;
    align-items: start;
  }
  @media (max-width: 1000px) {
    .alloc-body {
      grid-template-columns: 1fr;
    }
  }
  .alloc-table {
    font-size: 12px;
  }
  .alloc-table td,
  .alloc-table th {
    vertical-align: middle;
  }
  .alloc-table tr.err td {
    background: var(--red-soft);
  }
  .c-count {
    width: 96px;
  }
  .c-max {
    width: 60px;
    text-align: right;
    color: var(--tia-muted);
  }
  .alloc-table :global(input) {
    width: 84px;
    text-align: right;
    font-family: var(--font-mono);
    border: 1px solid var(--tia-border);
    border-radius: 3px;
    padding: 2px 4px;
    background: var(--bg-card);
  }
  .mono {
    font-family: var(--font-mono);
  }
  .range {
    color: var(--tia-blue-dark);
  }
  .desc {
    color: var(--tia-muted);
  }
  .prefix {
    display: inline-block;
    min-width: 22px;
    padding: 0 4px;
    margin-right: 4px;
    border-radius: 3px;
    background: var(--accent);
    color: var(--accent-contrast);
    font-family: var(--font-mono);
    font-weight: 700;
    text-align: center;
  }
  .badge-int {
    margin-left: 6px;
    padding: 0 5px;
    border-radius: 8px;
    background: var(--bg-card-2);
    border: 1px solid var(--tia-border-light);
    color: var(--tia-muted);
    font-size: 10px;
  }
  .pool {
    margin-top: 12px;
    padding: 10px 12px;
    border: 1px solid var(--tia-border-light);
    border-radius: 4px;
    background: var(--bg-card-2);
  }
  .pool.err {
    border-color: var(--tia-fault);
    background: var(--red-soft);
  }
  .pool-head {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    margin-bottom: 6px;
  }
  .bar {
    height: 8px;
    background: var(--border-subtle);
    border-radius: 4px;
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--tia-online);
  }
  .pool.err .fill {
    background: var(--tia-fault);
  }
  .pool-msg {
    margin-top: 6px;
    font-size: 11px;
    color: var(--tia-fault);
  }
  .save-msg {
    margin-top: 10px;
    font-size: 11px;
    color: var(--tia-muted);
  }
  .alloc-help {
    border: 1px solid var(--tia-border-light);
    border-radius: 4px;
    background: var(--bg-card-2);
    padding: 10px 12px;
    font-size: 12px;
  }
  .alloc-help h2 {
    margin: 0 0 6px;
    font-size: 13px;
    color: var(--tia-blue-dark);
  }
  .alloc-help dl {
    margin: 8px 0;
  }
  .alloc-help dt {
    margin-top: 8px;
    font-weight: 600;
  }
  .alloc-help dd {
    margin: 2px 0 0;
    color: var(--tia-muted);
  }
  .alloc-help .tip {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--tia-border-light);
    color: var(--tia-text);
  }
</style>
