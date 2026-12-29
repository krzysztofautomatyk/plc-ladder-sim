<script lang="ts">
  /** A whole project of TIA Portal: devices, networks and all blocks, to look at here. */
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { tia } from "./tia.svelte";
  import { projectFiles } from "../projects/projectFiles.svelte";
  import { api } from "../../shared/ipc/api";
  import { mirror } from "../mirror/mirror.svelte";
  import { refreshImport } from "./refresh";

  const sessions = $derived((tia.status?.sessions ?? []).filter((s) => s.project));
  let chosen = $state<number | "file" | null>(null);
  let file = $state("");
  let compile = $state(true);
  let panels = $state(true);
  let drives = $state(false);
  let hardware = $state(false);
  let panelsAgain = $state(false);
  const source = $derived(chosen ?? sessions[0]?.processId ?? "file");
  const busy = $derived(!!tia.busy);
  const siemens = $derived(plc.controller === "siemens");
  const ready = $derived(source !== "file" || !!file);
  const nameOf = (path: string) => path.split(/[\\/]/).at(-1) ?? path;

  function use(path: string) {
    file = path;
    chosen = "file";
  }

  async function pick() {
    const res = await api.pickTiaProject();
    if (!res.ok) tia.error = res.error ?? "";
    else if (res.data) use(res.data);
    await projectFiles.load();
  }

  async function run(fresh: boolean) {
    const session = sessions.find((s) => s.processId === source);
    const origin = session ? { processId: session.processId, version: session.version, path: "" } : { processId: 0, version: 0, path: file };
    // A project that is open in TIA Portal belongs to the user; compiling would change it.
    const found = await tia.readWhole(origin, { compile, hardware: true, drives, panels, before: "" });
    if (!found) return;
    if (fresh || !siemens) await plc.newProject(found.mirror.name, "siemens");
    mirror.take(found.id, found.mirror);
  }
</script>

{#if mirror.index?.path}
  <section class="card">
    <h2><Icon name="refresh" size={15} /> {t("Odśwież „{0}”", mirror.index.name)}</h2>
    <p>{t("Pobiorę tylko bloki zmienione od ostatniego importu ({0}). Reszta zostaje.", new Date(mirror.index.readAt).toLocaleString(localeTag()))}</p>
    <label class="check"><input type="checkbox" bind:checked={hardware} disabled={busy} /> <span>{t("Odczytaj też urządzenia i sieci")}</span></label>
    <label class="check"><input type="checkbox" bind:checked={panelsAgain} disabled={busy} /> <span>{t("Odczytaj też panele HMI, około 3 minuty na panel")}</span></label>
    <div class="row">
      <button type="button" class="tia-btn tia-btn-primary" disabled={busy} onclick={() => void refreshImport(hardware, panelsAgain)}>
        <Icon name="refresh" size={14} /> {t("Odśwież zmienione")}
      </button>
    </div>
  </section>
{/if}
<section class="card">
  <h2><span class="number">1</span> {t("Skąd importować")}</h2>
  {#each sessions as s (s.processId)}
    <label class="check">
      <input type="radio" name="tia-origin" checked={source === s.processId} disabled={busy} onchange={() => (chosen = s.processId)} />
      <span>{t("Otwarty w TIA Portal V{0}:", s.version)} <strong>{s.project.split(/[\\/]/).at(-1)}</strong></span>
    </label>
  {/each}
  {#if file}
    <label class="check">
      <input type="radio" name="tia-origin" checked={source === "file"} disabled={busy} onchange={() => (chosen = "file")} />
      <span>{t("Z pliku:")} <strong>{nameOf(file)}</strong> <small title={file}>{file}</small></span>
    </label>
  {/if}
  <div class="row">
    <button type="button" class="tia-btn" class:tia-btn-primary={!sessions.length && !file} disabled={busy} onclick={pick}>
      <Icon name="folder-open" size={14} /> {t("Wybierz projekt z dysku…")}
    </button>
    <span class="muted">{t("TIA Portal otworzy go w tle, bez okna.")}</span>
  </div>
  {#if projectFiles.tia.length}
    <div class="recent">
      <strong>{t("Ostatnio wybrane")}</strong>
      {#each projectFiles.tia.slice(0, 6) as r (r.path)}
        <span>
          <button type="button" class="file" disabled={busy || !r.found} title={r.path} onclick={() => use(r.path)}>
            <Icon name="clock" size={13} /> <b>{r.name}</b> <small>{r.found ? r.path : t("nie ma już tego pliku")}</small>
          </button>
          <button type="button" class="tia-btn" aria-label={t("Usuń {0} z listy", r.name)} onclick={() => void projectFiles.forget(r.path)}>×</button>
        </span>
      {/each}
    </div>
  {/if}
</section>
<section class="card">
  <h2><span class="number">2</span> {t("Import")}</h2>
  <p>
    {t("Wczytam urządzenia, podsieci, topologię, wszystkie bloki (LAD, FBD, STL, SCL, GRAPH), typy, tagi i tabele. Duży projekt trwa kilkanaście minut. To podgląd 1:1: symulator tych bloków nie wykonuje.")}
  </p>
  <label class="check">
    <input type="checkbox" bind:checked={compile} disabled={busy} />
    <span>
      {t("Skompiluj bloki, których TIA Portal bez tego nie wyda. {0}", source === "file" ? t("Plik na dysku się nie zmieni.") : t("Otwarty projekt może być potem niezapisany; o zapisie decydujesz w TIA Portal."))}
    </span>
  </label>
  <label class="check"><input type="checkbox" bind:checked={panels} disabled={busy} /> <span>{t("Ekrany, zmienne i listy tekstów paneli HMI, około 3 minuty na panel")}</span></label>
  <label class="check">
    <input type="checkbox" bind:checked={drives} disabled={busy} />
    <span>{t("Dane napędów (prędkości, rampy, limity). TIA Portal otwiera każdy napęd osobno, więc trwa to kilkanaście sekund na sztukę.")}</span>
  </label>
  <div class="row">
    {#if siemens}
      <button type="button" class="tia-btn tia-btn-primary big" disabled={busy || !ready} onclick={() => run(false)}>
        <Icon name="download" size={14} /> {t("Importuj do „{0}”", plc.projectName)}
      </button>
    {/if}
    <button type="button" class="tia-btn" class:tia-btn-primary={!siemens} class:big={!siemens} disabled={busy || !ready} onclick={() => run(true)}>
      <Icon name="file-plus" size={14} /> {t("Importuj jako nowy projekt")}
    </button>
  </div>
</section>

<style>
  small {
    color: var(--text-muted);
    margin-left: 6px;
  }
  .recent {
    display: grid;
    gap: 4px;
  }
  .recent span {
    display: flex;
    gap: 6px;
  }
  .file {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
    border: 1px solid var(--tia-border);
    border-radius: 6px;
    background: var(--bg-card);
    color: inherit;
    font: inherit;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .file:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .file:disabled {
    opacity: 0.5;
  }
</style>
