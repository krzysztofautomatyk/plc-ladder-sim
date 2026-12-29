<script lang="ts">
  /** Runs the imported program, and says how it goes. */
  import Button from "../../shared/components/Button.svelte";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { s7 } from "./s7.svelte";
  import { STATES } from "./words";

  onMount(() => void s7.meet());
  const s = $derived(s7.on ? s7.status : null);
  const SPEEDS: [number, string][] = [[0.1, "0,1×"], [0.5, "0,5×"], [1, "1×"], [2, "2×"], [5, "5×"], [10, "10×"], [0, "maks."]];
  const CYCLES = [1, 5, 10, 20, 50, 100, 200];
  const about = () => mirror.open({ key: "sim", label: t("Symulacja") });
  const time = (ms: number) => {
    const t = Math.floor(ms / 1000);
    return `${Math.floor(t / 3600)}:${String(Math.floor(t / 60) % 60).padStart(2, "0")}:${String(t % 60).padStart(2, "0")}`;
  };
</script>

<div class="bar" role="toolbar" aria-label={t("Symulator S7")} data-state={s?.state ?? "empty"}>
  {#if !s}
    <Button kind="primary" disabled={s7.busy || !mirror.index?.cpus.length} onclick={() => void s7.load()}>
      <Icon name="play" size={16} /> {s7.busy ? t("Wczytywanie programu…") : t("Symuluj program")}
    </Button>
    <span class="hint">{t("Wykona bloki tego importu w aplikacji, bez TIA Portal i bez sterownika.")}</span>
  {:else}
    <strong class="state"><i></i>{STATES()[s.state]}</strong>
    {#if s.state === "run"}
      <Button title={t("Zatrzymuje czas; wartości zostają")} onclick={() => void s7.control("pause")}>{t("Pauza")}</Button>
    {:else}
      <Button kind="primary" disabled={s.state === "fault"} onclick={() => void s7.control("run")}><Icon name="play" size={12} /> {t("Uruchom")}</Button>
    {/if}
    <Button disabled={s.state === "fault"} title={t("Wykonuje jeden cykl i czeka")} onclick={() => void s7.control("step")}>{t("1 cykl")}</Button>
    <Button disabled={s.state === "stop"} onclick={() => void s7.control("stop")}><Icon name="stop" size={12} /> {t("Stop")}</Button>
    <Button title={t("Wszystkie zmienne dostają wartości startowe")} onclick={() => void s7.control("cold")}><Icon name="refresh" size={12} /> {t("Restart")}</Button>
    <label>{t("Tempo")}
      <select value={s.speed} onchange={(e) => void s7.settings(s.cycleMs, Number(e.currentTarget.value))}>
        {#each SPEEDS as [n, text] (n)}<option value={n}>{text}</option>{/each}
      </select>
    </label>
    <label>{t("Cykl")}
      <select value={s.cycleMs} onchange={(e) => void s7.settings(Number(e.currentTarget.value), s.speed)}>
        {#each CYCLES as n (n)}<option value={n}>{t("{0} ms", n)}</option>{/each}
      </select>
    </label>
    <span class="facts" title={t("Zegar CPU: {0}", s.clock)}>
      {t("{0} · cykl {1} · {2} ms", time(s.nowMs), s.scans.toLocaleString(localeTag()), (s.scanUs / 1000).toFixed(1))}
      {#if s.state === "run" && s.speed > 0 && s.pace > 0 && s.pace < s.speed * 0.9}<b title={t("Komputer nie nadąża z tym tempem. Ustaw dłuższy cykl.")}>{t("tempo {0}×", s.pace.toFixed(2))}</b>{/if}
    </span>
    {#if s.forces.length}<Button class="forced" onclick={about}><Icon name="lock" size={12} /> {t("Wymuszone: {0}", s.forces.length)}</Button>{/if}
    {#if s.events.length}<Button class={["events", { bad: s.state === "fault" }]} onclick={about}><Icon name="warning" size={12} /> {t("Zdarzenia: {0}", s.events.length)}</Button>{/if}
    <Button onclick={about}><Icon name="activity" size={12} /> {t("Szczegóły")}</Button>
    <Button aria-label={t("Zakończ symulację")} title={t("Zakończ symulację")} onclick={() => void s7.unload()}>×</Button>
  {/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 8px;
    align-items: center;
    padding: 6px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-card);
    font-size: 14px;
  }
  .bar[data-state="run"] {
    border-bottom: 2px solid var(--green);
  }
  .bar[data-state="fault"] {
    border-bottom: 2px solid var(--red);
  }
  .state {
    display: inline-flex;
    gap: 7px;
    align-items: center;
    min-width: 72px;
  }
  .state i {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--amber);
  }
  [data-state="run"] .state i {
    background: var(--green);
  }
  [data-state="fault"] .state i {
    background: var(--red);
  }
  label {
    display: flex;
    gap: 5px;
    align-items: center;
    color: var(--text-muted);
  }
  .hint,
  .facts {
    color: var(--text-muted);
  }
  .facts {
    font-family: var(--font-mono);
    font-size: 14px;
  }
  .facts b {
    color: var(--amber-text);
  }
  .bar :global(.forced) {
    border-color: var(--amber);
    background: var(--amber-soft);
    color: var(--amber-text);
  }
  .bar :global(.bad) {
    border-color: var(--red);
    color: var(--red);
  }
</style>
