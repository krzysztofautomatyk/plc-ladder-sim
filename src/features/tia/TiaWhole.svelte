<script lang="ts">
  /** A whole project of TIA Portal: devices, networks and all blocks, to look at here. */
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "../../shared/stores/tia.svelte";
  import { mirror } from "../mirror/mirror.svelte";

  const sessions = $derived((tia.status?.sessions ?? []).filter((s) => s.project));
  let chosen = $state<number | "file" | null>(null);
  let path = $state("");
  let compile = $state(true);
  const source = $derived(chosen ?? sessions[0]?.processId ?? "file");
  const file = $derived(path.trim().replace(/^"|"$/g, ""));
  const busy = $derived(!!tia.busy);
  const siemens = $derived(plc.controller === "siemens");
  const ready = $derived(source !== "file" || /\.ap\d+(_\d+)?$/i.test(file));

  async function run(fresh: boolean) {
    const session = sessions.find((s) => s.processId === source);
    const origin = session ? { processId: session.processId, version: session.version, path: "" } : { processId: 0, version: 0, path: file };
    // A project that is open in TIA Portal belongs to the user; compiling would change it.
    const found = await tia.readWhole(origin, compile);
    if (!found) return;
    if (fresh || !siemens) await plc.newProject(found.mirror.name, "siemens");
    mirror.take(found.id, found.mirror);
  }
</script>

<section class="card">
  <h2><span class="number">1</span> Skąd importować</h2>
  {#each sessions as s (s.processId)}
    <label class="check">
      <input type="radio" name="tia-origin" checked={source === s.processId} disabled={busy} onchange={() => (chosen = s.processId)} />
      <span>Otwarty w TIA Portal V{s.version}: <strong>{s.project.split(/[\\/]/).at(-1)}</strong></span>
    </label>
  {/each}
  <label class="check">
    <input type="radio" name="tia-origin" checked={source === "file"} disabled={busy} onchange={() => (chosen = "file")} />
    <span>Z pliku projektu. TIA Portal otworzy go w tle, bez okna</span>
  </label>
  {#if source === "file"}
    <input
      class="path"
      aria-label="Ścieżka pliku projektu TIA Portal"
      placeholder="C:\Users\…\Projekt\Projekt.ap19"
      spellcheck="false"
      disabled={busy}
      bind:value={path}
    />
  {/if}
</section>
<section class="card">
  <h2><span class="number">2</span> Import</h2>
  <p>
    Wczytam urządzenia, podsieci, topologię, wszystkie bloki (LAD, FBD, STL, SCL, GRAPH), typy, tagi i tabele. Duży projekt trwa
    kilkanaście minut. To podgląd 1:1: symulator tych bloków nie wykonuje.
  </p>
  <label class="check">
    <input type="checkbox" bind:checked={compile} disabled={busy} />
    <span>
      Skompiluj bloki, których TIA Portal bez tego nie wyda.
      {source === "file" ? "Plik na dysku się nie zmieni." : "Otwarty projekt może być potem niezapisany; o zapisie decydujesz w TIA Portal."}
    </span>
  </label>
  <div class="row">
    {#if siemens}
      <button type="button" class="tia-btn tia-btn-primary big" disabled={busy || !ready} onclick={() => run(false)}>
        <Icon name="download" size={14} /> Importuj do „{plc.projectName}”
      </button>
    {/if}
    <button type="button" class="tia-btn" class:tia-btn-primary={!siemens} class:big={!siemens} disabled={busy || !ready} onclick={() => run(true)}>
      <Icon name="file-plus" size={14} /> Importuj jako nowy projekt
    </button>
  </div>
</section>

<style>
  .path {
    width: 100%;
    min-height: 32px;
    font-family: var(--font-mono);
  }
</style>
