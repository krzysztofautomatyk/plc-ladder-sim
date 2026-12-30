<script lang="ts">
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
</script>

<div class="lad-paper">
  <div class="tia-page-header">
    <div>
      <h1>{t("Mathematical operations")}</h1>
      <p>{t("IEC-style blocks available in the ladder palette (drag into a network).")}</p>
    </div>
    <Button kind="primary" onclick={() => plc.setView("ladder")}
      >{t("Open ladder editor")}</Button
    >
  </div>

  <div class="tia-table-wrap">
    <table class="tia-table">
      <thead>
        <tr>
          <th>{t("Block")}</th>
          <th>{t("Operation")}</th>
          <th>{t("Operands")}</th>
          <th>{t("Notes")}</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td><strong>{t("ADD")}</strong></td>
          <td>{t("dest = a + b")}</td>
          <td>{t("R / MR / IW words")}</td>
          <td>{t("Overflow → PLC FAULT/STOP")}</td>
        </tr>
        <tr>
          <td><strong>{t("SUB")}</strong></td>
          <td>{t("dest = a − b")}</td>
          <td>{t("R / MR / IW")}</td>
          <td>{t("Checked arithmetic")}</td>
        </tr>
        <tr>
          <td><strong>{t("MUL")}</strong></td>
          <td>{t("dest = a × b")}</td>
          <td>{t("R / MR / IW")}</td>
          <td>{t("Overflow → FAULT")}</td>
        </tr>
        <tr>
          <td><strong>{t("DIV")}</strong></td>
          <td>{t("dest = a ÷ b")}</td>
          <td>{t("R / MR / IW")}</td>
          <td>{t("Divide-by-zero → FAULT")}</td>
        </tr>
        <tr>
          <td><strong>MOVE</strong></td>
          <td>{t("dest := source")}</td>
          <td>{t("Words or bits")}</td>
          <td>{t("Executes when power flow TRUE")}</td>
        </tr>
        <tr>
          <td><strong>{t("CMP")}</strong></td>
          <td>== &lt;&gt; &gt; &gt;= &lt; &lt;=</td>
          <td>{t("Two addresses")}</td>
          <td>{t("Result AND-ed into power rail")}</td>
        </tr>
      </tbody>
    </table>

    <p style:margin-top="16px" style:font-size="12px" style:color="var(--tia-muted)" style:line-height="1.5">
      {t("Demo network 4: set")} <code>R40</code> ≥ <code>R41</code> {t("(Watch / process image), then RUN — MOVE copies to")} <code>R42</code> {t("and sets")} <code>Q3</code>.
    </p>
  </div>
</div>
