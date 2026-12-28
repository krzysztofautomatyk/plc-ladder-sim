<script lang="ts">
  /** Name and PLC of a new project. The PLC stays for the life of the project. */
  import Dialog from "../shared/components/Dialog.svelte";
  import Icon, { type IconName } from "../shared/components/Icon.svelte";
  import { plc } from "../shared/stores/plc.svelte";
  import { STATION_NAME, stationContent, stationWatchTable } from "../shared/lib/siemensStation";
  import type { Controller } from "../shared/lib/types";
  import { newProject } from "./newProject.svelte";

  const uid = $props.id();
  let name = $state(plc.uniqueProjectName("New_Project"));
  let controller = $state<Controller>("plc_sim");
  let start = $state<"empty" | "station">("empty");
  let touched = $state(false);

  const CONTROLLERS: { id: Controller; name: string; icon: IconName; text: string; example: string }[] = [
    {
      id: "plc_sim",
      name: "PLC Sim",
      icon: "play",
      text: "Własna, prosta notacja symulatora. Najszybszy start do nauki i testów.",
      example: "I0 · Q1 · M5 · R10 · MR3 · T0",
    },
    {
      id: "siemens",
      name: "Siemens S7-1200 / S7-1500",
      icon: "cpu",
      text: "Adresy, tagi, OB1, FC i DB jak w TIA Portal. Program przeniesiesz do TIA Portal i z powrotem.",
      example: "%I0.0 · %Q0.1 · %M10.5 · %MW20 · %DB1.DBW4",
    },
  ];

  const text = $derived(name.trim());
  const error = $derived(
    !text
      ? "Podaj nazwę projektu."
      : plc.projects.some((p) => p.name.toLowerCase() === text.toLowerCase())
        ? "Ta nazwa jest już zajęta."
        : "",
  );

  /** The example brings its name, as long as the user has not typed one. */
  function begin(what: "empty" | "station") {
    start = what;
    if (!touched) name = plc.uniqueProjectName(what === "station" ? STATION_NAME : "New_Project");
  }

  const close = () => (newProject.asking = false);

  function create() {
    touched = true;
    if (error) return;
    close();
    if (controller === "siemens" && start === "station") {
      void plc.newProject(text, controller, stationContent(), stationWatchTable());
    } else {
      void plc.newProject(text, controller);
    }
  }
</script>

<Dialog title="Nowy projekt" width={560} onClose={close} onSubmit={create}>
  <div class="field">
    <label for="{uid}-name">Nazwa projektu</label>
    <input
      id="{uid}-name"
      type="text"
      data-autofocus
      maxlength="80"
      autocomplete="off"
      spellcheck="false"
      bind:value={name}
      oninput={() => (touched = true)}
      aria-invalid={touched && !!error}
      aria-describedby="{uid}-error"
    />
    <span id="{uid}-error" class="error">{touched ? error : ""}</span>
  </div>
  <fieldset>
    <legend>Sterownik</legend>
    {#each CONTROLLERS as c (c.id)}
      <label class="card" class:chosen={controller === c.id}>
        <input type="radio" name="{uid}-controller" value={c.id} bind:group={controller} />
        <Icon name={c.icon} size={20} />
        <span class="about">
          <strong>{c.name}</strong>
          <span>{c.text}</span>
          <code>{c.example}</code>
        </span>
      </label>
    {/each}
    <p>Sterownika nie zmienia się później, bo decyduje o adresach w całym projekcie.</p>
  </fieldset>
  {#if controller === "siemens"}
    <fieldset class="start">
      <legend>Zacznij od</legend>
      <label class="line">
        <input type="radio" name="{uid}-start" value="empty" checked={start === "empty"} onchange={() => begin("empty")} />
        <span><strong>Pusty program</strong> — OB1 i jeden blok FC</span>
      </label>
      <label class="line">
        <input type="radio" name="{uid}-start" value="station" checked={start === "station"} onchange={() => begin("station")} />
        <span>
          <strong>Przepompownia ścieków</strong> — gotowy, działający przykład: dwie pompy, alarmy i symulacja zbiornika
        </span>
      </label>
    </fieldset>
  {/if}
  {#snippet footer()}
    <button type="button" class="tia-btn" onclick={close}>Anuluj</button>
    <button type="submit" class="tia-btn tia-btn-primary" disabled={!!error}>Utwórz projekt</button>
  {/snippet}
</Dialog>

<style>
  .field {
    display: grid;
    gap: 5px;
    margin-bottom: 14px;
  }
  .field label,
  legend {
    font-weight: 600;
  }
  .field input {
    min-height: 34px;
    font-size: 13px;
  }
  .error {
    font-size: 12px;
    color: var(--red-text);
    min-height: 1.2em;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  legend {
    padding: 0 0 6px;
  }
  .card {
    display: grid;
    grid-template-columns: auto auto 1fr;
    gap: 12px;
    align-items: center;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-card);
    cursor: pointer;
  }
  .card:hover {
    background: var(--bg-hover);
  }
  .card.chosen {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .card:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .about {
    display: grid;
    gap: 3px;
    font-size: 12px;
  }
  .about strong {
    font-size: 13px;
  }
  .about code {
    color: var(--text-muted);
  }
  .start {
    margin-top: 14px;
  }
  .line {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 12.5px;
    cursor: pointer;
  }
  fieldset p {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
