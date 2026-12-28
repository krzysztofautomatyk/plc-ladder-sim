<script lang="ts">
  /**
   * PLC tags table — TIA-style symbol table for bits & registers.
   */
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { DataType, MemArea, PlcSymbol } from "../../shared/lib/types";
  import { uid } from "../../shared/lib/demoProgram";
  import { displayFor, lastIndex, symbolDraft as draft } from "./symbolDraft.svelte";
  import { parseVarString } from "../ladder/lib/addressFormat";
  import { addressError, tagNameLength } from "../ladder/lib/elementFields";
  import { freeIndex, takenIndexes } from "../ladder/lib/freeAddress";

  const dirty = $derived(draft.isDirty());

  $effect(() => {
    draft.sync(plc.symbols);
  });

  const siemens = $derived(plc.controller === "siemens");
  /** Typed addresses that are not good yet, by the id of the row. */
  let wrong = $state<Record<string, string>>({});

  function onAddress(r: PlcSymbol, text: string) {
    const address = parseVarString(text)?.address;
    const kind = address && isWord(address.area) ? "word" : "bit";
    const error = !address
      ? "Przykłady: %I0.0, %Q0.1, %M10.2, %MW20, %IW64, %QW64, %DB1.DBW4"
      : address.bit != null
        ? "Tag dostaje cały rejestr, nie jego bit."
        : addressError(address, kind, plc.memoryConfig);
    wrong = { ...wrong, [r.id]: error ?? "" };
    if (error || !address) return;
    r.area = address.area;
    r.index = address.index;
    r.address_display = displayFor(r.area, r.index);
    if (isWord(r.area) === (r.data_type === "bool")) r.data_type = isWord(r.area) ? "int" : "bool";
    draft.rows = [...draft.rows];
  }

  /** The next free input, so that a new row never doubles an address. */
  function addSiemensRow() {
    const taken = takenIndexes(plc.programs, draft.rows);
    const index = freeIndex("discrete", taken, plc.memoryConfig) ?? 0;
    const names = new Set(draft.rows.map((r) => r.name.toLowerCase()));
    let n = 1;
    while (names.has(`tag_${n}`)) n += 1;
    draft.rows = [
      ...draft.rows,
      {
        id: uid("tag"),
        name: `Tag_${n}`,
        area: "discrete",
        index,
        data_type: "bool",
        comment: "",
        address_display: displayFor("discrete", index),
      },
    ];
  }

  function addRow() {
    if (siemens) return addSiemensRow();
    draft.rows = [
      ...draft.rows,
      {
        id: uid("tag"),
        name: "New_Tag",
        area: "discrete",
        index: 0,
        data_type: "bool",
        comment: "",
        address_display: "I0",
      },
    ];
  }

  function removeRow(id: string) {
    draft.rows = draft.rows.filter((r) => r.id !== id);
  }

  const isWord = (area: MemArea) =>
    area === "holding" || area === "input_reg" || area === "memory_word";

  function onAreaChange(r: PlcSymbol, area: MemArea) {
    r.area = area;
    r.index = Math.min(r.index, lastIndex(area, plc.memoryConfig));
    r.address_display = displayFor(area, r.index);
    if (isWord(area) === (r.data_type === "bool")) r.data_type = isWord(area) ? "word" : "bool";
    draft.rows = [...draft.rows];
  }

  function onIndexChange(r: PlcSymbol, index: number) {
    r.index = index;
    r.address_display = displayFor(r.area, r.index);
    draft.rows = [...draft.rows];
  }
</script>

<div class="lad-paper">
  <div class="tia-page-header">
    <div>
      <h1>PLC tags</h1>
      {#if siemens}
        <p>
          Tagi jak w TIA Portal: %I, %Q, %M, %IW, %QW, %MW. Nazwa z kropką, np. <code>Motor.Predkosc</code>, to
          zmienna w bloku danych Motor, a %DB1.DBW to blok Data_block_1.
        </p>
      {:else}
        <p>Named bits and registers: I / Q / M / R / MR / IW (canonical R = holding; MW alias accepted in ladder).</p>
      {/if}
    </div>
    <div class="tia-actions">
      <button type="button" class="tia-btn" onclick={addRow}>+ Tag</button>
      <button type="button" class="tia-btn tia-btn-primary" onclick={() => draft.save()}>Save table</button>
    </div>
  </div>

  {#if dirty}
    <p
      role="status"
      style="margin:0;padding:8px 12px;background:var(--amber-soft);font-size:12px;border:1px solid var(--tia-border);border-top:none"
    >
      Unsaved changes: the ladder keeps using the saved tags until you press Save table.
    </p>
  {/if}

  <div class="tia-table-wrap">
    <table class="tia-table">
      <thead>
        <tr>
          <th style="width:{siemens ? 24 : 14}%">{siemens ? "Name" : "Label ≤10"}</th>
          <th style="width:12%">Data type</th>
          {#if siemens}
            <th style="width:18%">Logical address</th>
          {:else}
            <th style="width:12%">Area</th>
            <th style="width:10%">Address</th>
            <th style="width:12%">Display</th>
          {/if}
          <th>Comment</th>
          <th style="width:60px"></th>
        </tr>
      </thead>
      <tbody>
        {#each draft.rows as r (r.id)}
          <tr>
            <td>
              <input
                bind:value={r.name}
                maxlength={tagNameLength()}
                title={siemens ? "Nazwa tagu, do 60 znaków" : "Short label max 10 characters"}
                style="font-family:var(--font-mono);font-weight:700"
              />
            </td>
            <td>
              <select
                value={r.data_type}
                onchange={(e) => {
                  r.data_type = e.currentTarget.value as DataType;
                  draft.rows = [...draft.rows];
                }}
              >
                <option value="bool" disabled={isWord(r.area)}>Bool</option>
                <option value="word" disabled={!isWord(r.area)}>Word</option>
                <option value="int" disabled={!isWord(r.area)}>Int</option>
                {#if siemens}
                  <option value="u_int" disabled={!isWord(r.area)}>UInt</option>
                {:else}
                  <option value="d_int" disabled={!isWord(r.area)}>DInt</option>
                {/if}
              </select>
            </td>
            {#if siemens}
              <td>
                <input
                  value={displayFor(r.area, r.index)}
                  onchange={(e) => onAddress(r, e.currentTarget.value)}
                  aria-label={`Address of ${r.name}`}
                  aria-invalid={!!wrong[r.id]}
                  title={wrong[r.id] || "np. %I0.0, %MW20, %DB1.DBW4"}
                  spellcheck="false"
                  style="font-family:var(--font-mono)"
                />
                {#if wrong[r.id]}<small style="color:var(--red-text)">{wrong[r.id]}</small>{/if}
              </td>
            {:else}
            <td>
              <select
                value={r.area}
                onchange={(e) => onAreaChange(r, e.currentTarget.value as MemArea)}
              >
                <option value="discrete">I (Input)</option>
                <option value="coil">Q (Output)</option>
                <option value="holding">R (Holding)</option>
                <option value="input_reg">IW (Input register)</option>
                <option value="memory_bit">M (Marker)</option>
                <option value="memory_word">MR (Internal register)</option>
              </select>
            </td>
            <td>
              <NumberInput
                max={lastIndex(r.area, plc.memoryConfig)}
                label={`Address of ${r.name}`}
                hint="Zakres ustawia Memory allocation."
                value={r.index}
                oninput={(n) => onIndexChange(r, n)}
              />
            </td>
            <td><code>{r.address_display || displayFor(r.area, r.index)}</code></td>
            {/if}
            <td>
              <input bind:value={r.comment} placeholder="Full description…" title="Full description" />
            </td>
            <td>
              <button type="button" class="tia-btn" onclick={() => removeRow(r.id)}>×</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>
