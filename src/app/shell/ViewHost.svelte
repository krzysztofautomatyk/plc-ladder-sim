<script lang="ts">
  /** The view that the chosen tab stands for. */
  import { LadderEditor } from "../../features/ladder";
  import MainProgramView from "../../features/ladder/components/MainProgramView.svelte";
  import WatchForceView from "../../features/watch/WatchForceView.svelte";
  import SymbolTableView from "../../features/symbols/SymbolTableView.svelte";
  import DbView from "../../features/siemens/DbView.svelte";
  import TagTableView from "../../features/siemens/TagTableView.svelte";
  import Button from "../../shared/components/Button.svelte";
  import NothingOpen from "./NothingOpen.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import { api } from "../../shared/ipc/api";
  import type { Component } from "svelte";
  import type { AppView } from "../../shared/types";
  import { plc } from "../../shared/stores/plc.svelte";

  let { view: v }: { view: AppView } = $props();

  function onError(error: unknown) {
    void api.logWindowError(error instanceof Error ? `${error.message}\n${error.stack ?? ""}` : String(error));
    plc.problem = t("Ten widok przestał działać: {0}", error instanceof Error ? error.message : String(error));
  }

  /** Large views that many sessions never open; they are read when first shown. */
  const later: Partial<Record<AppView, () => Promise<{ default: Component }>>> = {
    mirror: () => import("../../features/mirror/MirrorView.svelte"),
    mcp: () => import("../../features/mcp/McpView.svelte"),
    tia: () => import("../../features/tia/TiaView.svelte"),
    github: () => import("../../features/github/GithubView.svelte"),
    modbus: () => import("../../features/modbus/ModbusConfigView.svelte"),
    regmap: () => import("../../features/modbus/WaterTankRegisterMapView.svelte"),
    audit: () => import("../../features/audit/AuditPanel.svelte"),
    logs: () => import("../../features/diagnostics/LogsView.svelte"),
    diagnostics: () => import("../../features/diagnostics/DiagnosticsView.svelte"),
    memory: () => import("../../features/memory/MemoryView.svelte"),
    alloc: () => import("../../features/memory/MemoryAllocationView.svelte"),
    math: () => import("../../features/docs/MathHelpView.svelte"),
  };
</script>

<!-- An error in one view must not take the PLC, the saving and the other views with it. -->
<svelte:boundary onerror={onError}>
  {@render chosen()}
  {#snippet failed(_, again)}
    <div class="failed" role="alert">
      <p>{t("Ten widok przestał działać. Program i symulacja działają dalej.")}</p>
      <Button onclick={again}>{t("Otwórz widok ponownie")}</Button>
    </div>
  {/snippet}
</svelte:boundary>

{#snippet chosen()}
{#if v === "none"}
  <NothingOpen />
{:else if v === "ladder"}
  {#if plc.activeProgram.kind === "main"}
    <MainProgramView />
  {:else}
    <LadderEditor />
  {/if}
{:else if v === "watch"}
  <WatchForceView />
{:else if v === "tags"}
  {#if plc.controller === "siemens"}<TagTableView />{:else}<SymbolTableView />{/if}
{:else if v === "db"}
  <DbView />
{:else if later[v]}
  {#await later[v]() then { default: View }}
    <View />
  {:catch error}
    <p role="alert">{t("Nie udało się otworzyć widoku: {0}", error instanceof Error ? error.message : String(error))}</p>
  {/await}
{/if}
{/snippet}

<style>
  .failed {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    height: 100%;
    color: var(--text);
    font-size: 14px;
  }
  .failed p {
    margin: 0;
  }
</style>
