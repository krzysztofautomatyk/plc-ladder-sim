/**
 * Signals on the time chart. The PLC side keeps a sample of every scan and this
 * store collects them a few times a second, so no pulse is lost in between.
 */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import type { TracePoint } from "../../shared/types";
import { parseVarString } from "../../shared/ladder/address/addressFormat";
import { append, noSamples, type Samples } from "./trendChart";

export const MAX_SIGNALS = 16;
const POLL_MS = 150;

class Trend {
  /** The chart is shown in the Watch view, and its signals are recorded. */
  open = $state(false);
  /** Addresses as text (Q0, T1, R5.3), in the order of the chart. */
  signals = $state.raw<string[]>([]);
  samples = $state.raw<Samples>(noSamples());
  error = $state("");
  /** Number of the recording that `samples` come from. */
  private id = 0;
  private next = 0;
  private viewers = 0;
  private timer: ReturnType<typeof setInterval> | undefined;
  private asking = false;

  toggle(first: string[]) {
    this.open = !this.open;
    if (this.open && this.signals.length === 0) this.signals = first.slice(0, 8);
    void this.choose();
  }

  /** Open the chart with these signals added. */
  show(addresses: string[]) {
    this.open = true;
    this.set([...this.signals, ...addresses]);
  }

  set(addresses: string[]) {
    const all = [...new Set(addresses)].filter((a) => parseVarString(a));
    this.signals = all.slice(0, MAX_SIGNALS);
    void this.choose();
    if (all.length > MAX_SIGNALS) this.error = t("Na wykresie mieści się {0} sygnałów.", MAX_SIGNALS);
  }

  remove(address: string) {
    this.set(this.signals.filter((a) => a !== address));
  }

  /** Tell the PLC side what to record. It keeps the history of old signals. */
  private async choose() {
    this.error = "";
    this.id = 0;
    const wanted = this.open ? this.signals : [];
    const points = wanted.map((text): TracePoint => {
      const { area, index, bit } = parseVarString(text)!.address;
      return { area, index, bit: bit ?? null };
    });
    const res = await api.setTracePoints(points);
    // Another choice was made meanwhile.
    if (wanted !== (this.open ? this.signals : wanted)) return;
    if (!res.ok || !res.data) {
      this.error = res.error ?? t("Nie udało się włączyć zapisu.");
      return;
    }
    this.next = 0;
    this.samples = noSamples(points.length);
    this.id = res.data;
  }

  /** Collects while at least one chart is on the screen. */
  view(): () => void {
    if (this.viewers++ === 0) this.timer = setInterval(() => void this.collect(), POLL_MS);
    return () => {
      if (--this.viewers === 0) clearInterval(this.timer);
    };
  }

  async collect() {
    if (this.asking || !this.open || !this.id) return;
    this.asking = true;
    try {
      for (let more = true; more; ) {
        const { id } = this;
        const res = await api.readTrace(this.next);
        if (id !== this.id) return;
        if (!res.ok || !res.data) {
          this.error = res.error ?? t("Nie udało się odczytać zapisu.");
          return;
        }
        if (res.data.id !== id) {
          // Another window chose its own signals.
          this.id = 0;
          this.error = t("Zapis przejęło inne okno. Włącz wykres ponownie.");
          return;
        }
        if (res.data.ms.length) this.samples = append(this.samples, res.data);
        this.next = res.data.next;
        more = res.data.more;
      }
    } finally {
      this.asking = false;
    }
  }
}

export const trend = new Trend();
