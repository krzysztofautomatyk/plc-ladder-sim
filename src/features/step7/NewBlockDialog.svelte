<script lang="ts">
  /** A new block, data block or data type in the imported project. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Dialog from "../../shared/components/Dialog.svelte";
  import { sessions } from "./session/sessions.svelte";
  import { mirror } from "../mirror/mirror.svelte";

  let { onClose }: { onClose: () => void } = $props();
  const KINDS = $derived([["FB", t("FB: blok funkcyjny z pamięcią")], ["FC", t("FC: funkcja")], ["OB", t("OB: wykonywany w każdym cyklu")], ["DB", t("DB: blok danych")], ["UDT", t("Typ danych PLC")]] as const);
  let kind = $state<(typeof KINDS)[number][0]>("FB");
  let language = $state("FBD");
  let name = $state("");
  let of = $state("");
  const languages = $derived(kind === "FB" ? ["FBD", "LAD", "SCL", "STL", "GRAPH"] : ["FBD", "LAD", "SCL", "STL"]);
  const blocks = $derived([...mirror.byName.values()].filter((i) => i.kind === "block" && i.class === "FB").map((i) => i.name).sort());
  async function make(e: SubmitEvent) {
    e.preventDefault();
    if (await sessions.create(kind, name.trim(), languages.includes(language) ? language : "FBD", kind === "DB" ? of : "")) onClose();
  }
</script>

<Dialog title={t("Nowy blok")} {onClose}>
  <form onsubmit={make}>
    <label>{t("Rodzaj")} <select bind:value={kind}>{#each KINDS as [k, text] (k)}<option value={k}>{text}</option>{/each}</select></label>
    <!-- svelte-ignore a11y_autofocus -->
    <label>{t("Nazwa")} <input autofocus required maxlength="125" bind:value={name} /></label>
    {#if kind === "DB"}
      <label>{t("Instancja bloku")} <select bind:value={of}><option value="">{t("(zwykły blok danych)")}</option>{#each blocks as b (b)}<option>{b}</option>{/each}</select></label>
    {:else if kind !== "UDT"}
      <label>{t("Język")} <select bind:value={language}>{#each languages as l (l)}<option>{l}</option>{/each}</select></label>
    {/if}
    <p><Button type="submit" kind="primary" disabled={sessions.busy || !name.trim()}>{t("Utwórz")}</Button> <Button onclick={onClose}>{t("Anuluj")}</Button></p>
  </form>
</Dialog>

<style>
  form {
    display: grid;
    gap: 10px;
    min-width: 340px;
  }
  label {
    display: grid;
    gap: 4px;
  }
  p {
    margin: 4px 0 0;
  }
</style>
