<script lang="ts">
  /**
   * PLC tags table — TIA-style symbol table for bits & registers.
   */
  import { plc } from "../../shared/stores/plc.svelte";
  import type { DataType, MemArea, PlcSymbol } from "../../shared/lib/types";
  import { uid } from "../../shared/lib/demoProgram";
  import { displayFor, symbolDraft as draft } from "./symbolDraft.svelte";

  const dirty = $derived(draft.isDirty());

  $effect(() => {
    draft.sync(plc.symbols);
  });

  function addRow() {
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

  function onAreaChange(r: PlcSymbol, area: MemArea) {
    r.area = area;
    r.address_display = displayFor(area, r.index);
    r.data_type =
      area === "holding" || area === "input_reg" || area === "memory_word" ? "word" : "bool";
    draft.rows = [...draft.rows];
  }

  function onIndexChange(r: PlcSymbol, index: number) {
    r.index = Math.max(0, index);
    r.address_display = displayFor(r.area, r.index);
    draft.rows = [...draft.rows];
  }
</script>

<div class="lad-paper">
  <div class="tia-page-header">
    <div>
      <h1>PLC tags</h1>
      <p>Named bits and registers: I / Q / M / R / MR / IW (canonical R = holding; MW alias accepted in ladder).</p>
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
          <th style="width:14%">Label ≤10</th>
          <th style="width:12%">Data type</th>
          <th style="width:12%">Area</th>
          <th style="width:10%">Address</th>
          <th style="width:12%">Display</th>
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
                maxlength="10"
                title="Short label max 10 characters"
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
                <option value="bool">Bool</option>
                <option value="word">Word</option>
                <option value="int">Int</option>
                <option value="d_int">DInt</option>
              </select>
            </td>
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
              <input
                type="number"
                min="0"
                value={r.index}
                oninput={(e) => {
                  // An edit counts as unsaved while it is typed; an emptied field waits for the next digit.
                  if (e.currentTarget.value !== "") onIndexChange(r, Number(e.currentTarget.value));
                }}
                onchange={(e) => onIndexChange(r, Number(e.currentTarget.value))}
              />
            </td>
            <td><code>{r.address_display || displayFor(r.area, r.index)}</code></td>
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
