<script lang="ts">
  /** Shown while no project is open. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { askNewProject } from "../../features/projects/newProject.svelte";
  import { openExample } from "../../features/sim7/example";
  import { exercises, EXERCISES, said } from "../../features/exercises/exercises.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { projectHistory, when } from "../projects/history";
  import { shell } from "./shell.svelte";

  const past = $derived(projectHistory());
  const next = $derived(EXERCISES.find((e) => !exercises.passed.includes(e.id)) ?? EXERCISES[0]!);
</script>

<div class="welcome">
  <span class="welcome-mark">{t("PLC")}</span>
  <h1>{t("PLC Ladder Simulator")}</h1>
  <p>
    {t("No project is open. Choose one that was opened before, open a")}
    <code>.plcproj</code> {t("file, or create a new project.")}
  </p>
  {#if past.length}
    <ul class="past" aria-label={t("Historia otwieranych")}>
      {#each past.slice(0, 5) as p (p.id)}<li><button type="button" onclick={() => void plc.openProject(p.id)}><Icon name="clock" size={16} /><span>{p.name}</span><small>{p.kind} · {when(p.at)}</small></button></li>{/each}
      {#if past.length > 5}<li><button type="button" onclick={() => (shell.projectsOpen = true)}><Icon name="folder-open" size={16} /><span>{t("Wszystkie projekty… ({0})", past.length)}</span></button></li>{/if}
    </ul>
  {/if}
  <Button kind="primary" onclick={() => void exercises.open(next)}>
    <Icon name="play" size={16} />
    {exercises.passed.length ? t("Następne ćwiczenie: {0}", said(next.title)) : t("Zacznij od pierwszego ćwiczenia: {0}", said(next.title))}
  </Button>
  <p class="how">{t("Zadanie, pusty program i przycisk, który sprawdza rozwiązanie. Zajmuje kilka minut.")}</p>
  <div class="learn">
    <Button onclick={() => askNewProject()}><Icon name="file-plus" size={16} /> {t("New Project")}</Button>
    <Button onclick={() => plc.setView("github")}><Icon name="github" size={16} /> {t("Otwórz z GitHuba…")}</Button>
    <Button onclick={() => (shell.exercisesOpen = true)}><Icon name="check" size={16} /> {t("Ćwiczenia…")}</Button>
    <Button title={t("Nowy projekt z gotowym programem S7-1500, instalacją i wizualizacją")} onclick={() => void openExample()}>
      <Icon name="play" size={16} /> {t("Przykład S7: linia pakowania")}
    </Button>
  </div>
</div>

<style>
  .welcome {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    text-align: center;
    padding: 30px;
    color: var(--text-muted);
    background: var(--bg-editor);
  }
  .welcome-mark {
    display: inline-grid;
    place-items: center;
    width: 64px;
    height: 64px;
    background: var(--accent);
    color: var(--cds-text-on-color);
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 8px;
  }
  .welcome h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 400;
    color: var(--text-strong);
  }
  .welcome p {
    margin: 0 0 12px;
    max-width: 480px;
    font-size: 14px;
    line-height: 1.5;
  }
  .welcome .how {
    margin: 6px 0 16px;
    font-size: 13px;
  }
  .past {
    width: min(480px, 100%);
    margin: 0 0 16px;
    padding: 0;
    border-top: 1px solid var(--border-subtle);
    list-style: none;
  }
  .past button {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    min-height: 36px;
    padding: 0 10px;
    border: 0;
    border-bottom: 1px solid var(--border-subtle);
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .past button:hover {
    background: var(--bg-hover);
  }
  .past span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .past small {
    color: var(--text-muted);
  }
  .learn {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
  }
  .welcome code {
    font-family: var(--font-mono);
    background: var(--bg-card);
    border: 1px solid var(--border);
    padding: 1px 5px;
    color: var(--text);
  }
</style>
