<script lang="ts">
  /**
   * The application shell: menu bar with the quick icons, navigator, editor tabs, Watch/Force panel and status bar.
   * It only puts the parts together; each of them is in `shell/`.
   */
  import { onMount, untrack } from "svelte";
  import AuditBanner from "../features/audit/AuditBanner.svelte";
  import ExerciseBar from "../features/exercises/ExerciseBar.svelte";
  import { exercises } from "../features/exercises/exercises.svelte";
  import { github } from "../features/github/github.svelte";
  import { clientImport } from "../features/mcp/follow.svelte";
  import OfferBar from "../features/mcp/OfferBar.svelte";
  import { mirror } from "../features/mirror/mirror.svelte";
  import { recovery } from "../features/step7/session/recovery.svelte";
  import { scene } from "../features/sim7/scene.svelte";
  import { updates } from "../features/updates/updates.svelte";
  import { language } from "../shared/i18n/index.svelte";
  import { announcer } from "../shared/stores/announce.svelte";
  import { api } from "../shared/ipc/api";
  import { listenCloseRequested, listenUpdateProgress } from "../shared/ipc/events";
  import { mcp } from "../shared/stores/mcp.svelte";
  import { plc } from "../shared/stores/plc.svelte";
  import { tia } from "../features/tia/tia.svelte";
  import { settings } from "../shared/stores/settings.svelte";
  import { zoom } from "../shared/stores/zoom.svelte";
  import { unsaved } from "../shared/stores/unsaved.svelte";
  import { onBeforeUnload, onCloseRequested, onContextMenu, reportUnsaved } from "./dialogs/closeGuard";
  import { autoSaveNow } from "../features/projects/projectActions";
  import { projectFiles } from "../features/projects/projectFiles.svelte";
  import ProjectNavigator from "./projects/ProjectNavigator.svelte";
  import EditorTabs from "./shell/EditorTabs.svelte";
  import { editorHistory } from "./shell/history.svelte";
  import MenuBar from "./shell/MenuBar.svelte";
  import { shell } from "./shell/shell.svelte";
  import ShellDialogs from "./shell/ShellDialogs.svelte";
  import { keepFromBrowser, onShortcut } from "./shell/shortcuts";
  import StatusBar from "./shell/StatusBar.svelte";
  import { editorTabs } from "./shell/tabs.svelte";
  import ViewHost from "./shell/ViewHost.svelte";
  import WatchDock from "./shell/WatchDock.svelte";
  import { autostart } from "./autostart";
  import { tellStartNotices } from "./startNotices";
  import Welcome from "./shell/Welcome.svelte";

  onMount(() => {
    zoom.restore();
    void projectFiles.load();
    void plc.init().then(tellStartNotices).then(() => autostart());
    void recovery.start();
    plc.watchAudit();
    plc.watchModbus();
    const stops = [mcp.watch(), tia.watch(), updates.start(), () => plc.destroy()];
    let gone = false;
    // Listeners arrive later; one that comes after the end is stopped at once.
    for (const listener of [
      listenCloseRequested(() => void onCloseRequested()),
      listenUpdateProgress((done, total) => updates.progress(done, total)),
    ]) {
      void Promise.resolve(listener).then((stop) => (gone ? stop() : stops.push(stop)));
    }
    return () => {
      gone = true;
      for (const stop of stops) stop();
    };
  });

  $effect(() => {
    const timer = setInterval(() => void autoSaveNow(), settings.now.autoSaveSeconds * 1000);
    return () => clearInterval(timer);
  });
  $effect(() => {
    const timer = setInterval(() => void recovery.keep(), settings.now.recoverySeconds * 1000);
    return () => clearInterval(timer);
  });
  // The blocks have to be there before their drafts can be compared with them.
  $effect(() => {
    const project = mirror.index && !mirror.loading ? plc.activeProjectId : null;
    if (recovery.waiting) void untrack(() => recovery.offer(project));
  });

  editorTabs.follow();
  editorHistory.follow();
  github.follow();

  $effect(() => {
    document.documentElement.dataset.theme = plc.theme;
    if (!language.current) return;
    document.documentElement.lang = language.current;
    // The windows of the system for files speak it too.
    void api.setLanguage(language.current);
  });

  const anyDirty = $derived(unsaved.anyDirty);
  $effect(() => {
    void reportUnsaved(anyDirty);
  });

  $effect(() => {
    const id = mirror.id;
    untrack(() => void mirror.follow(id));
  });

  // An AI client with full access changes the project and the simulation as well.
  $effect(() => {
    const status = mcp.status;
    untrack(() => {
      void clientImport.follow(status);
      if (status?.scenes?.length || scene.offered) void scene.follow(status?.scenes ?? []);
    });
  });

  // The MCP server can look at a project for Siemens, so it has to know the open one.
  $effect(() => {
    tia.share(plc.controller === "siemens" && plc.activeProjectId !== null ? plc.tiaProject() : null);
  });

  function focusOpenTab() {
    document.querySelector<HTMLElement>(".editor-tab.active [role=tab]")?.focus();
  }
</script>

<svelte:window onbeforeunload={onBeforeUnload} oncontextmenu={onContextMenu} onkeydowncapture={keepFromBrowser} onkeydown={onShortcut} />

<div class="app-shell">
  <MenuBar />

  <div class="app-workspace">
    <ProjectNavigator onOpenProgramCalls={(id) => (shell.callsOf = id)} />

    <main class="center-column">
      {#if plc.faultBanner}
        <p class="fault-banner" role="alert">{plc.faultBanner}</p>
      {/if}
      <AuditBanner onHide={focusOpenTab} />
      <OfferBar />

      {#if shell.hasProject}
        <EditorTabs />
        {#if exercises.current && plc.view === "ladder"}<ExerciseBar onlist={() => (shell.exercisesOpen = true)} />{/if}
        <div class="center-body" id="editor-panel" role="tabpanel" aria-labelledby="open-editor"><ViewHost view={plc.view} /></div>
      {:else if plc.view === "github"}
        <!-- A project can come from there when none is open yet. -->
        <div class="center-body"><ViewHost view="github" /></div>
      {:else}
        <Welcome />
      {/if}
    </main>

    {#if shell.hasProject}<WatchDock />{/if}
  </div>

  <StatusBar />
</div>

<ShellDialogs />
<!-- Stands here for good: a reader tells only what changes in a region that it already knows. -->
<div class="sr-only" role="status" data-announcer>{announcer.text}</div>
