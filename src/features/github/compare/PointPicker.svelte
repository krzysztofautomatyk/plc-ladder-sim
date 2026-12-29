<script lang="ts">
  /** One side of the comparison: the window, a branch or a version. */
  import { localeTag, t } from "../../../shared/i18n/index.svelte";
  import { github } from "../github.svelte";
  import { branchKey, comparison, type PointKey } from "./comparison.svelte";

  let { label, value, onchoose }: { label: string; value: PointKey; onchoose: (key: PointKey) => void } = $props();

  const day = (at: string) => new Date(at).toLocaleString(localeTag(), { dateStyle: "short", timeStyle: "short" });
  /** A version older than the ones the history has loaded. */
  const known = $derived(
    value === "" || value === "now" || value === "nothing" || value.startsWith("branch:") || github.versions.some((v) => v.id === value),
  );
</script>

<label>
  <span>{label}</span>
  <select {value} onchange={(e) => onchoose(e.currentTarget.value)}>
    <option value="now">{t("Projekt otwarty w aplikacji")}</option>
    <optgroup label={t("Gałęzie na GitHubie")}>
      {#each comparison.branches as branch (branch.name)}
        <option value={branchKey(branch.name)}>{branch.name} · {branch.last.title}</option>
      {/each}
    </optgroup>
    <optgroup label={t("Wersje tego projektu")}>
      {#each github.versions as version (version.id)}
        <option value={version.id}>{version.title} · {day(version.at)} · {version.id.slice(0, 7)}</option>
      {/each}
      {#if !known}<option {value}>{value.slice(0, 7)}</option>{/if}
      <option value="nothing">{t("Pusty projekt (przed pierwszą wersją)")}</option>
    </optgroup>
  </select>
</label>

<style>
  label {
    display: grid;
    gap: 4px;
    flex: 1 1 150px;
    min-width: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  select {
    width: 100%;
    min-height: 32px;
  }
</style>
