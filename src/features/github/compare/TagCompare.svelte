<script lang="ts">
  /** Tags that differ, the old line next to the new one. */
  import { t } from "../../../shared/i18n/index.svelte";
  import { kindName } from "../words";
  import { tagCells, type TagDiff } from "./projects";

  let { tags }: { tags: TagDiff[] } = $props();
  const heads = $derived([t("Nazwa"), t("Adres"), t("Typ"), t("Opis")]);
</script>

<div class="tia-table-wrap">
  <table class="tia-table">
    <thead>
      <tr>
        <th>{t("Zmiana")}</th>
        {#each heads as head (head)}<th>{head}</th>{/each}
        {#each heads as head (head)}<th>{head}</th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each tags as tag (tag.key)}
        {@const [old, now] = [tag.before && tagCells(tag.before), tag.after && tagCells(tag.after)]}
        <tr>
          <td>{kindName(tag.kind)}</td>
          {#each heads as head, i (head)}
            <td class:first={i === 0} class:gone={!!old && old[i] !== now?.[i]} class:empty={!old}>{old?.[i] ?? ""}</td>
          {/each}
          {#each heads as head, i (head)}
            <td class:first={i === 0} class:come={!!now && old?.[i] !== now[i]} class:empty={!now}>{now?.[i] ?? ""}</td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  td {
    user-select: text;
  }
  .first {
    border-left: 2px solid var(--border-strong);
  }
  .gone {
    background: var(--red-soft);
    color: var(--red-text);
  }
  .come {
    background: var(--green-soft);
    color: var(--green-text);
  }
  .empty {
    background: var(--bg-hover);
  }
</style>
