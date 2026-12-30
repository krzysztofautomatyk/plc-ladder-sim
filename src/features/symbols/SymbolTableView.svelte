<script lang="ts">
  /**
   * PLC tags table — TIA-style symbol table for bits & registers.
   */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import NumberInput from "../../shared/components/NumberInput.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import type { DataType, MemArea, PlcSymbol } from "../../shared/types";
  import { uid } from "../../shared/samples/demoProgram";
  import { displayFor, lastIndex, symbolDraft as draft } from "./symbolDraft.svelte";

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
      <h1>{t("PLC tags")}</h1>
      <p>{t("Named bits and registers: I / Q / M / R / MR / IW (canonical R = holding; MW alias accepted in ladder).")}</p>
    </div>
    <div class="tia-actions">
      <Button onclick={addRow}>{t("+ Tag")}</Button>
      <Button kind="primary" onclick={() => draft.save()}>{t("Save table")}</Button>
    </div>
  </div>

  {#if dirty}
    <p
      role="status"
      style:margin="0" style:padding="8px 12px" style:background="var(--amber-soft)" style:font-size="12px" style:border="1px solid var(--tia-border)" style:border-top="none"
    >
      {t("Unsaved changes: the ladder keeps using the saved tags until you press Save table.")}
    </p>
  {/if}

  <div class="tia-table-wrap">
    <table class="tia-table tags">
      <thead>
        <tr>
          <th>{t("Label ≤10")}</th>
          <th>{t("Data type")}</th>
          <th>{t("Area")}</th>
          <th>{t("Address")}</th>
          <th>{t("Display")}</th>
          <th style:width="50%">{t("Comment")}</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each draft.rows as r (r.id)}
          <tr>
            <td>
              <input
                bind:value={r.name}
                maxlength="10"
                title={t("Short label max 10 characters")}
                style:font-family="var(--font-mono)" style:font-weight="600" style:min-width="112px"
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
                <option value="bool" disabled={isWord(r.area)}>{t("Bool")}</option>
                <option value="word" disabled={!isWord(r.area)}>{t("Word")}</option>
                <option value="int" disabled={!isWord(r.area)}>{t("Int")}</option>
                <option value="d_int" disabled={!isWord(r.area)}>{t("DInt")}</option>
                <option value="real" disabled={!isWord(r.area)}>{t("Real")}</option>
              </select>
            </td>
            <td>
              <select
                style:min-width="104px"
                value={r.area}
                onchange={(e) => onAreaChange(r, e.currentTarget.value as MemArea)}
              >
                <option value="discrete">{t("I (Input)")}</option>
                <option value="coil">{t("Q (Output)")}</option>
                <option value="holding">{t("R (Holding)")}</option>
                <option value="input_reg">{t("IW (Input register)")}</option>
                <option value="memory_bit">{t("M (Marker)")}</option>
                <option value="memory_word">{t("MR (Internal register)")}</option>
              </select>
            </td>
            <td>
              <NumberInput
                max={lastIndex(r.area, plc.memoryConfig)}
                label={t("Address of {0}", r.name)}
                hint={t("Zakres ustawia Memory allocation.")}
                value={r.index}
                oninput={(n) => onIndexChange(r, n)}
              />
            </td>
            <td><code>{r.address_display || displayFor(r.area, r.index)}</code></td>
            <td>
              <input bind:value={r.comment} placeholder={t("Full description…")} title={t("Full description")} />
            </td>
            <td>
              <Button onclick={() => removeRow(r.id)}>×</Button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .tags :is(td, th) {
    padding-inline: 6px;
  }
</style>
