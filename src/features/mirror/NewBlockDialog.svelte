<script lang="ts">
  /** A new block, data block or data type in the imported project. */
  import Dialog from "../../shared/components/Dialog.svelte";
  import { editor } from "./editor.svelte";
  import { mirror } from "./mirror.svelte";

  let { onClose }: { onClose: () => void } = $props();
  const KINDS = [["FB", "FB: blok funkcyjny z pamięcią"], ["FC", "FC: funkcja"], ["OB", "OB: wykonywany w każdym cyklu"], ["DB", "DB: blok danych"], ["UDT", "Typ danych PLC"]] as const;
  let kind = $state<(typeof KINDS)[number][0]>("FB");
  let language = $state("FBD");
  let name = $state("");
  let of = $state("");
  const languages = $derived(kind === "FB" ? ["FBD", "LAD", "SCL", "STL", "GRAPH"] : ["FBD", "LAD", "SCL", "STL"]);
  const blocks = $derived([...mirror.byName.values()].filter((i) => i.kind === "block" && i.class === "FB").map((i) => i.name).sort());
  async function make(e: SubmitEvent) {
    e.preventDefault();
    if (await editor.create(kind, name.trim(), languages.includes(language) ? language : "FBD", kind === "DB" ? of : "")) onClose();
  }
</script>

<Dialog title="Nowy blok" {onClose}>
  <form onsubmit={make}>
    <label>Rodzaj <select bind:value={kind}>{#each KINDS as [k, text] (k)}<option value={k}>{text}</option>{/each}</select></label>
    <!-- svelte-ignore a11y_autofocus -->
    <label>Nazwa <input autofocus required maxlength="125" bind:value={name} /></label>
    {#if kind === "DB"}
      <label>Instancja bloku <select bind:value={of}><option value="">(zwykły blok danych)</option>{#each blocks as b (b)}<option>{b}</option>{/each}</select></label>
    {:else if kind !== "UDT"}
      <label>Język <select bind:value={language}>{#each languages as l (l)}<option>{l}</option>{/each}</select></label>
    {/if}
    <p><button type="submit" class="tia-btn tia-btn-primary" disabled={editor.busy || !name.trim()}>Utwórz</button> <button type="button" class="tia-btn" onclick={onClose}>Anuluj</button></p>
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
