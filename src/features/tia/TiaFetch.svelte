<script lang="ts">
  /** From TIA Portal to here: a new project, or the program of the open one. */
  import Icon from "../../shared/components/Icon.svelte";
  import { dialogs } from "../../shared/stores/dialogs.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "../../shared/stores/tia.svelte";
  import TiaFindings from "./TiaFindings.svelte";

  let { onDone }: { onDone: (note: string) => Promise<void> } = $props();
  const busy = $derived(!!tia.busy);
  const siemens = $derived(plc.controller === "siemens");

  async function take(replace: boolean) {
    const content = tia.imported?.project;
    if (!content) return;
    if (replace) {
      const agreed = await dialogs.confirm({
        title: `Zastąpić program w „${plc.projectName}”?`,
        text: "Programy, tagi i wartości początkowe zostaną zastąpione danymi z TIA Portal. Obecny stan zostanie na liście projektów jako kopia „przed TIA”.",
        confirmLabel: "Zastąp",
      });
      if (!agreed) return;
      const error = await plc.replaceFromTia(content);
      if (error) {
        tia.error = error;
        return;
      }
    } else {
      await plc.newProject(tia.project?.project || content.name, "siemens", content);
    }
    tia.note("ok", `Program jest w aplikacji, w projekcie „${plc.projectName}”`);
    await onDone("Pobrano z TIA Portal do aplikacji");
    const beside = tia.beside;
    tia.imported = null;
    plc.setView("ladder");
    if (beside) await tia.sideBySide(false);
  }
</script>

{#if tia.target}
  <section class="card">
    <h2><span class="number">2</span> Program z {tia.cpu}</h2>
    {#if !tia.imported}
      <p>Pobiorę bloki, tagi i komentarze. Projekt w TIA Portal się nie zmieni.</p>
      <div class="row">
        <button type="button" class="tia-btn tia-btn-primary big" disabled={busy} onclick={() => tia.read()}>
          <Icon name="download" size={14} /> Pobierz program
        </button>
      </div>
    {:else}
      {@const found = tia.imported}
      <div class="numbers">
        <span><strong>{found.project.programs.length}</strong> bloków</span>
        <span><strong>{found.project.tags.length}</strong> tagów</span>
        <span><strong>{found.networks}</strong> sieci w edytorze</span>
        {#if found.kept}<span class="kept"><strong>{found.kept}</strong> sieci zachowanych bez symulacji</span>{/if}
      </div>
      <TiaFindings list={found.findings} />
      {#if found.uncompiled}
        <p class="notice">
          Program w TIA Portal nie jest skompilowany, a TIA Portal wydaje tylko skompilowane bloki.
          <button type="button" class="tia-btn" disabled={busy} onclick={() => tia.read(true)}
            >Skompiluj w TIA Portal i pobierz ponownie</button
          >
        </p>
      {/if}
      <label class="check">
        <input type="checkbox" bind:checked={tia.beside} />
        <span>Ustaw TIA Portal obok aplikacji</span>
      </label>
      <div class="row">
        <button type="button" class="tia-btn tia-btn-primary big" disabled={busy} onclick={() => take(false)}>
          <Icon name="file-plus" size={14} /> Otwórz jako nowy projekt
        </button>
        {#if siemens}
          <button type="button" class="tia-btn" disabled={busy} onclick={() => take(true)}
            >Zastąp program w „{plc.projectName}”</button
          >
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  .numbers {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .numbers span {
    padding: 6px 12px;
    border-radius: 6px;
    background: var(--bg-card);
    border: 1px solid var(--tia-border);
  }
  .numbers .kept {
    border-color: var(--amber);
  }
</style>
