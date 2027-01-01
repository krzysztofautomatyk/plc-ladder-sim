<script lang="ts">
  /** Everything that opens above the shell: dialogs, the message at the bottom and the file inputs. */
  import { t } from "../../shared/i18n/index.svelte";
  import ExercisesDialog from "../../features/exercises/ExercisesDialog.svelte";
  import ExportAiDialog from "../../features/export/ExportAiDialog.svelte";
  import { exportAi } from "../../features/export/exportAi.svelte";
  import { ElementPropertiesDialog } from "../../features/ladder";
  import LadderDialogs from "../../features/ladder/components/LadderDialogs.svelte";
  import ProgramCallsDialog from "../../features/ladder/components/ProgramCallsDialog.svelte";
  import UsageSearchDialog from "../../features/ladder/components/UsageSearchDialog.svelte";
  import { ladder } from "../../features/ladder/lib/ladderEditing.svelte";
  import { valueMenu } from "../../features/sim7/valueMenu.svelte";
  import { why } from "../../features/sim7/why.svelte";
  import WhyDialog from "../../features/sim7/WhyDialog.svelte";
  import RecoveryDialog from "../../features/step7/session/RecoveryDialog.svelte";
  import { recovery } from "../../features/step7/session/recovery.svelte";
  import { review } from "../../features/step7/session/review.svelte";
  import PlcopenDialog from "../../features/plcopen/PlcopenDialog.svelte";
  import { plcopen } from "../../features/plcopen/plcopen.svelte";
  import UpdateDialog from "../../features/updates/UpdateDialog.svelte";
  import { updates } from "../../features/updates/updates.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import DialogHost from "../../shared/components/DialogHost.svelte";
  import { messages } from "../../shared/stores/messages.svelte";
  import { formats } from "../../shared/stores/formats.svelte";
  import { plc } from "../../shared/stores/plc.svelte";
  import { unsaved } from "../../shared/stores/unsaved.svelte";
  import AboutDialog from "../dialogs/AboutDialog.svelte";
  import NewProjectDialog from "../projects/NewProjectDialog.svelte";
  import ProjectsDialog from "../projects/ProjectsDialog.svelte";
  import SettingsDialog from "../dialogs/SettingsDialog.svelte";
  import ShortcutsDialog from "../dialogs/ShortcutsDialog.svelte";
  import QuitDialog from "../dialogs/QuitDialog.svelte";
  import SavedFileNotice from "../dialogs/SavedFileNotice.svelte";
  import UnsavedChangesDialog from "../dialogs/UnsavedChangesDialog.svelte";
  import { quitApplication } from "../dialogs/closeGuard";
  import { newProject } from "../../features/projects/newProject.svelte";
  import MessageList from "./MessageList.svelte";
  import MessageToast from "./MessageToast.svelte";
  import { shell } from "./shell.svelte";

  function take(e: Event, use: (file: File) => Promise<unknown>) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) void use(file);
    input.value = "";
  }

  async function confirmQuit() {
    shell.quitOpen = false;
    await quitApplication();
  }
</script>

{#if formats.menu}<ContextMenu {...formats.menu} onClose={() => (formats.menu = null)} />{/if}
{#if valueMenu.request}{#key valueMenu.request}<ContextMenu {...valueMenu.request} onClose={valueMenu.close} />{/key}{/if}
{#if why.asked}{#key why.asked}<WhyDialog />{/key}{/if}
<MessageToast />
{#if messages.open}<MessageList />{/if}

<input
  bind:this={shell.blockInput}
  type="file"
  accept="application/json,.json"
  hidden
  onchange={(e) => take(e, (file) => plc.importJsonFile(file))}
/>
<input
  bind:this={shell.projectInput}
  type="file"
  accept=".plcproj,application/json,.json"
  hidden
  onchange={(e) => take(e, (file) => plc.importProjectFile(file))}
/>
<input bind:this={shell.plcopenInput} type="file" accept=".xml,application/xml,text/xml" hidden onchange={(e) => take(e, (file) => plcopen.read(file))} />
<PlcopenDialog />
{#if shell.projectsOpen}<ProjectsDialog onClose={() => (shell.projectsOpen = false)} />{/if}

{#if plc.dialogOpen && plc.editingElement}
  <ElementPropertiesDialog
    element={plc.editingElement}
    label={plc.labelFor(plc.editingElement.id)}
    subtitle={t("{0}, Network {1}", plc.program.name, plc.program.rungs.findIndex((r) => r.id === plc.editingRungId) + 1)}
    onClose={() => plc.closeElementEditor()}
    onApply={(el, label, tags) => ladder.applyDialog(el, label, tags)}
  />
{/if}

<LadderDialogs />

{#if shell.callsOf}
  <ProgramCallsDialog programId={shell.callsOf} onClose={() => (shell.callsOf = null)} />
{/if}

{#if shell.usageSearchOpen}
  <UsageSearchDialog onClose={() => (shell.usageSearchOpen = false)} />
{/if}

<SavedFileNotice />

{#if updates.open}
  <UpdateDialog />
{/if}

{#if exportAi.open}
  <ExportAiDialog />
{/if}

{#if shell.exercisesOpen}
  <ExercisesDialog onClose={() => (shell.exercisesOpen = false)} />
{/if}

{#if shell.aboutOpen}
  <AboutDialog onClose={() => (shell.aboutOpen = false)} />
{/if}

{#if shell.settingsOpen}
  <SettingsDialog onClose={() => (shell.settingsOpen = false)} />
{/if}

{#if review.asked}{#key review.asked}{#await import("../../features/github/compare/ReviewDialog.svelte") then { default: ReviewDialog }}<ReviewDialog />{/await}{/key}{/if}
{#if recovery.offered.length}<RecoveryDialog />{/if}

{#if shell.shortcutsOpen}
  <ShortcutsDialog onClose={() => (shell.shortcutsOpen = false)} />
{/if}

{#if shell.quitOpen}
  <QuitDialog
    labels={unsaved.dirtyLabels}
    onCancel={() => (shell.quitOpen = false)}
    onConfirm={() => void confirmQuit()}
  />
{/if}

{#if newProject.asking}<NewProjectDialog />{/if}
<DialogHost />

{#if unsaved.question}
  <UnsavedChangesDialog labels={unsaved.question} onAnswer={(discard) => unsaved.answer(discard)} />
{/if}
