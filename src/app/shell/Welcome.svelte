<script lang="ts">
  /** Shown while no project is open. */
  import { t } from "../../shared/i18n/index.svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { askNewProject } from "../../features/projects/newProject.svelte";
  import { openExample } from "../../features/sim7/example";
  import { shell } from "./shell.svelte";
</script>

<div class="welcome">
  <span class="welcome-mark">{t("PLC")}</span>
  <h1>{t("PLC Ladder Simulator")}</h1>
  <p>
    {t("No project is open. Choose a favorite project in the Project Navigator, open a")}
    <code>.plcproj</code> {t("file, or create a new project.")}
  </p>
  <button type="button" class="tia-btn tia-btn-primary" onclick={() => askNewProject()}>
    <Icon name="file-plus" size={14} /> {t("New Project")}
  </button>
  <div class="learn">
    <button type="button" class="tia-btn" onclick={() => (shell.exercisesOpen = true)}><Icon name="check" size={14} /> {t("Ćwiczenia…")}</button>
    <button type="button" class="tia-btn" title={t("Nowy projekt z gotowym programem S7-1500, instalacją i wizualizacją")} onclick={() => void openExample()}>
      <Icon name="play" size={14} /> {t("Przykład S7: linia pakowania")}
    </button>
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
    width: 54px;
    height: 54px;
    border-radius: 15px;
    background: linear-gradient(145deg, #3b82f6, #1d4ed8);
    color: #fff;
    font-size: 14px;
    font-weight: 800;
    box-shadow: 0 8px 24px rgba(37, 99, 235, 0.3);
    margin-bottom: 8px;
  }
  .welcome h1 {
    margin: 0;
    font-size: 20px;
    color: var(--text-strong);
  }
  .welcome p {
    margin: 0 0 12px;
    max-width: 430px;
    font-size: 12px;
    line-height: 1.5;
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
    border-radius: 4px;
    color: var(--text);
  }
</style>
