<script lang="ts">
  /** Runs the imported program, and says how it goes. */
  import Button from "../../shared/components/Button.svelte";
  import ContextMenu from "../../shared/components/ContextMenu.svelte";
  import type { MenuRequest } from "../../shared/components/menu";
  import { localeTag, t } from "../../shared/i18n/index.svelte";
  import { onMount } from "svelte";
  import Icon from "../../shared/components/Icon.svelte";
  import { mirror } from "../mirror/mirror.svelte";
  import { s7 } from "./s7.svelte";
  import { STATES } from "./words";

  let { short = false }: { /** Little room: the state is a lamp, and the single cycle is in the menu. */ short?: boolean } = $props();
  onMount(() => void s7.meet());
  const s = $derived(s7.on ? s7.status : null);
  const SPEEDS = $derived<[number, string][]>([[0.1, "0,1×"], [0.5, "0,5×"], [1, "1×"], [2, "2×"], [5, "5×"], [10, "10×"], [0, t("maks.")]]);
  const pace = (n: number) => SPEEDS.find(([speed]) => speed === n)?.[1] ?? `${n}×`;
  const CYCLES = [1, 5, 10, 20, 50, 100, 200];
  const about = () => mirror.open({ key: "sim", label: t("Symulacja") });
  const time = (ms: number) => {
    const t = Math.floor(ms / 1000);
    return `${Math.floor(t / 3600)}:${String(Math.floor(t / 60) % 60).padStart(2, "0")}:${String(t % 60).padStart(2, "0")}`;
  };

  function forces(e: MouseEvent & { currentTarget: HTMLElement }) {
    const box = e.currentTarget.getBoundingClientRect();
    menu = {
      x: box.left,
      y: box.bottom + 2,
      label: t("Wymuszone: {0}", s?.forces.length ?? 0),
      sections: [
        { items: [{ label: t("Zwolnij wszystkie"), icon: "lock", run: () => s7.releaseAll() }, { label: t("Szczegóły"), icon: "activity", run: about }] },
        { title: t("Zwolnij wymuszenie"), items: (s?.forces ?? []).slice(0, 12).map(([name, value]) => ({ label: `${name} = ${value}`, run: () => void s7.force(name, null) })) },
      ],
    };
  }
  let menu = $state.raw<MenuRequest | null>(null);
  function more(e: MouseEvent & { currentTarget: HTMLElement }) {
    if (!s) return;
    const box = e.currentTarget.getBoundingClientRect();
    menu = {
      x: box.right - 230,
      y: box.bottom + 2,
      label: t("Symulator S7"),
      sections: [
        {
          // As it was when the menu was opened: a menu does not run on.
          title: t("{0} · cykl {1} · {2} ms", time(s.nowMs), s.scans.toLocaleString(localeTag()), (s.scanUs / 1000).toFixed(1)),
          items: [
            { label: t("Szczegóły"), icon: "activity", run: about },
            { label: t("1 cykl"), icon: "chevron-right", title: t("Wykonuje jeden cykl i czeka"), disabled: s.state === "fault", run: () => s7.control("step") },
            { label: t("Restart"), icon: "refresh", title: t("Wszystkie zmienne dostają wartości startowe"), run: () => s7.control("cold") },
            { label: t("Stop"), icon: "stop", disabled: s.state === "stop", run: () => s7.control("stop") },
          ],
        },
        { title: t("Tempo"), items: SPEEDS.map(([n, label]) => ({ label, checked: s.speed === n, run: () => s7.settings(s.cycleMs, n) })) },
        { title: t("Cykl"), items: CYCLES.map((n) => ({ label: t("{0} ms", n), checked: s.cycleMs === n, run: () => s7.settings(n, s.speed) })) },
        { items: [{ label: t("Zakończ symulację"), icon: "x", run: () => s7.unload() }] },
      ],
    };
  }
</script>

<div class="bar" role="toolbar" aria-label={t("Symulator S7")} data-state={s?.state ?? "empty"}>
  {#if mirror.cpuNames.length > 1 && !short}
    <select aria-label={t("Sterownik")} title={t("Sterownik, którego program jest symulowany i pokazywany")} value={mirror.cpu} onchange={(e) => mirror.chooseCpu(Number(e.currentTarget.value))}>
      {#each mirror.cpuNames as name, at (name)}<option value={at}>{name}</option>{/each}
    </select>
  {/if}
  {#if !s}
    <Button kind="primary" disabled={s7.busy || !mirror.index?.cpus.length} title={s7.cpu >= 0 ? t("Teraz pracuje {0}. Wczytanie tego sterownika kończy tamtą symulację.", s7.status?.cpu ?? "") : t("Wykona bloki tego importu w aplikacji, bez TIA Portal i bez sterownika.")} onclick={() => void s7.load()}>
      <Icon name="play" size={16} /> {s7.busy ? t("Wczytywanie programu…") : t("Symuluj program")}
    </Button>
  {:else}
    <strong class="state" title={STATES()[s.state]}><i></i><span class:sr-only={short}>{STATES()[s.state]}</span></strong>
    {#if s.state === "run"}
      <Button title={t("Zatrzymuje czas; wartości zostają")} onclick={() => void s7.control("pause")}>{t("Pauza")}</Button>
    {:else}
      <Button kind="primary" disabled={s.state === "fault"} onclick={() => void s7.control("run")}><Icon name="play" size={12} /> {t("Uruchom")}</Button>
    {/if}
    {#if !short}<Button disabled={s.state === "fault"} title={t("Wykonuje jeden cykl i czeka")} onclick={() => void s7.control("step")}>{t("1 cykl")}</Button>{/if}
    {#if s.state === "run" && s.speed > 0 && s.pace > 0 && s.pace < s.speed * 0.9}<b class="slow" title={t("Komputer nie nadąża z tym tempem. Ustaw dłuższy cykl.")}>{t("tempo {0}×", s.pace.toFixed(2))}</b>{/if}
    {#if s.forces.length}<Button class="forced" aria-haspopup="menu" onclick={forces}><Icon name="lock" size={12} /> {t("Wymuszone: {0}", s.forces.length)}</Button>{/if}
    {#if s.events.length}<Button class={["events", { bad: s.state === "fault" }]} onclick={about}><Icon name="warning" size={12} /> {t("Zdarzenia: {0}", s.events.length)}</Button>{/if}
    <Button aria-label={t("Tempo {0}, cykl {1} ms", pace(s.speed), s.cycleMs)} title={t("Tempo, cykl, restart, szczegóły, koniec symulacji")} aria-haspopup="menu" onclick={more}>{pace(s.speed)} · {t("{0} ms", s.cycleMs)} <Icon name="chevron-down" size={16} /></Button>
  {/if}
</div>
{#if menu}<ContextMenu {...menu} onClose={() => (menu = null)} />{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    font-size: 14px;
  }
  .state {
    display: inline-flex;
    gap: 7px;
    align-items: center;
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
  .slow {
    color: var(--amber-text);
    font-family: var(--font-mono);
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
