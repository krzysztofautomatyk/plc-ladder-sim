<script lang="ts">
  /** The view that the chosen tab stands for. */
  import { LadderEditor } from "../../features/ladder";
  import MainProgramView from "../../features/ladder/components/MainProgramView.svelte";
  import WatchForceView from "../../features/watch/WatchForceView.svelte";
  import SymbolTableView from "../../features/symbols/SymbolTableView.svelte";
  import ModbusConfigView from "../../features/modbus/ModbusConfigView.svelte";
  import WaterTankRegisterMapView from "../../features/modbus/WaterTankRegisterMapView.svelte";
  import DbView from "../../features/siemens/DbView.svelte";
  import TagTableView from "../../features/siemens/TagTableView.svelte";
  import AuditPanel from "../../features/audit/AuditPanel.svelte";
  import LogsView from "../../features/diagnostics/LogsView.svelte";
  import DiagnosticsView from "../../features/diagnostics/DiagnosticsView.svelte";
  import MemoryView from "../../features/memory/MemoryView.svelte";
  import MemoryAllocationView from "../../features/memory/MemoryAllocationView.svelte";
  import NothingOpen from "./NothingOpen.svelte";
  import { t } from "../../shared/i18n/index.svelte";
  import type { Component } from "svelte";
  import type { AppView } from "../../shared/types";
  import { plc } from "../../shared/stores/plc.svelte";

  let { view: v }: { view: AppView } = $props();

  /** Large views that many sessions never open; they are read when first shown. */
  const later: Partial<Record<AppView, () => Promise<{ default: Component }>>> = {
    mirror: () => import("../../features/mirror/MirrorView.svelte"),
    mcp: () => import("../../features/mcp/McpView.svelte"),
    tia: () => import("../../features/tia/TiaView.svelte"),
    github: () => import("../../features/github/GithubView.svelte"),
    math: () => import("../../features/docs/MathHelpView.svelte"),
  };
</script>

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
{:else if v === "memory"}
  <MemoryView />
{:else if v === "alloc"}
  <MemoryAllocationView />
{:else if v === "modbus"}
  <ModbusConfigView />
{:else if v === "regmap"}
  <WaterTankRegisterMapView />
{:else if v === "audit"}
  <AuditPanel />
{:else if v === "logs"}
  <LogsView />
{:else if v === "diagnostics"}
  <DiagnosticsView />
{:else if later[v]}
  {#await later[v]() then { default: View }}
    <View />
  {:catch error}
    <p role="alert">{t("Nie udało się otworzyć widoku: {0}", error instanceof Error ? error.message : String(error))}</p>
  {/await}
{/if}
