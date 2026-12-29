<script lang="ts">
  /** Shown while no project is open. */
  import Button from "../../shared/components/Button.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { askNewProject } from "../../features/projects/newProject.svelte";
  import { openExample } from "../../features/sim7/example";
  import { exercises, EXERCISES, said } from "../../features/exercises/exercises.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { shell } from "./shell.svelte";

  const next = $derived(EXERCISES.find((e) => !exercises.passed.includes(e.id)) ?? EXERCISES[0]!);
</script>

<div class="welcome">
  <span class="welcome-mark">{t("PLC")}</span>
  <h1>{t("PLC Ladder Simulator")}</h1>
  <p>
    {t("No project is open. Choose a favorite project in the Project Navigator, open a")}
    <code>.plcproj</code> {t("file, or create a new project.")}
  </p>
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
