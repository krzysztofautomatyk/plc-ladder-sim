<script lang="ts">
  /** A project is open, but nothing of it: programs open only when the user picks them. */
  import { t } from "../../shared/i18n/index.svelte";
</script>

<div class="nothing">
  <p>{t("Nic nie jest otwarte.")}</p>
  <p>{t("Wybierz program, blok albo tabelę z drzewa projektu po lewej.")}</p>
</div>

<style>
  .nothing {
    display: grid;
    place-content: center;
    gap: 4px;
    height: 100%;
    background: var(--bg-editor);
    color: var(--text-muted);
    text-align: center;
  }
  p {
    margin: 0;
  }
</style>
