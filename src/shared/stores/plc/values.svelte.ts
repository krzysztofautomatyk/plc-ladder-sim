/** Written and forced values. */
import { t } from "../../i18n/index.svelte";
import { formatAddress } from "../../ladder/address/addressFormat";
import { api } from "../../ipc/api";
import type { MemArea, Seed } from "../../types";
import { errorDetail } from "./helpers";
import { AuditWatch } from "./audit.svelte";

export class Values extends AuditWatch {
  async toggleDiscrete(addr: number) {
    await this.setDiscreteValue(addr, !(this.memory.discrete_inputs[addr] ?? false));
  }

  async setDiscreteValue(addr: number, value: boolean) {
    const res = await api.setDiscrete(addr, value);
    if (res.ok) {
      const next = [...this.memory.discrete_inputs];
      while (next.length <= addr) next.push(false);
      next[addr] = value;
      this.memory = { ...this.memory, discrete_inputs: next };
    }
  }

  async setHolding(addr: number, value: number) {
    const res = await api.setHolding(addr, value);
    if (res.ok) {
      const next = [...this.memory.holding_registers];
      while (next.length <= addr) next.push(0);
      next[addr] = value;
      this.memory = { ...this.memory, holding_registers: next };
    }
  }

  async toggleMemoryBit(addr: number) {
    await this.setMemoryBitValue(addr, !(this.memory.memory_bits[addr] ?? false));
  }

  async setMemoryBitValue(addr: number, value: boolean) {
    const res = await api.setMemoryBit(addr, value);
    if (res.ok) {
      const next = [...this.memory.memory_bits];
      while (next.length <= addr) next.push(false);
      next[addr] = value;
      this.memory = { ...this.memory, memory_bits: next };
    }
  }

  /** Force an output by hand. Not in RUN, where the program owns Q. */
  async toggleCoil(addr: number) {
    if (this.status?.run_state === "run") return;
    await this.setCoilValue(addr, !(this.memory.coils[addr] ?? false));
  }

  async setCoilValue(addr: number, value: boolean) {
    if (this.status?.run_state === "run") return;
    const res = await api.setCoil(addr, value);
    if (res.ok) {
      const next = [...this.memory.coils];
      while (next.length <= addr) next.push(false);
      next[addr] = value;
      this.memory = { ...this.memory, coils: next };
    } else {
      this.problem = t("Q{0} not changed. Click the bit again or restart the app.{1}", addr, errorDetail(res.error));
    }
  }

  async setMemoryWord(addr: number, value: number) {
    const res = await api.setMemoryWord(addr, value);
    if (res.ok) {
      const next = [...this.memory.memory_words];
      while (next.length <= addr) next.push(0);
      next[addr] = value;
      this.memory = { ...this.memory, memory_words: next };
    }
  }

  // ── Process-image forces (Simulation mode) ────────────────────────────────

  async refreshForces(): Promise<void> {
    if (typeof api.getForces !== "function") return;
    const res = await api.getForces();
    if (res.ok && Array.isArray(res.data)) this.forces = res.data;
  }

  protected async refreshMemoryAfterForce(): Promise<void> {
    if (typeof api.getMemory !== "function") return;
    const res = await api.getMemory(true);
    if (res.ok && res.data) this.memory = res.data;
  }

  async setForce(
    area: MemArea,
    index: number,
    value: number,
    bit: number | null = null,
  ): Promise<boolean> {
    if (typeof api.setForceValue !== "function") return false;
    const res = await api.setForceValue(area, index, bit, value);
    if (!res.ok) {
      this.problem = t("Wymuszenie nieudane: {0}", res.error ?? t("błąd"));
      return false;
    }
    const rec = res.data ?? { area, index, bit, value };
    this.forces = [
      ...this.forces.filter(
        (f) =>
          !(
            f.area === rec.area &&
            f.index === rec.index &&
            (f.bit ?? null) === (rec.bit ?? null)
          ),
      ),
      rec,
    ];
    await this.refreshMemoryAfterForce();
    this.message = t("Wymuszono {0} = {1}", formatAddress({ area, index, bit: bit ?? undefined }), value);
    return true;
  }

  async releaseForce(area: MemArea, index: number, bit: number | null = null): Promise<boolean> {
    if (typeof api.releaseForceValue !== "function") return false;
    const res = await api.releaseForceValue(area, index, bit);
    if (!res.ok) {
      this.problem = t("Nie udało się zwolnić wymuszenia: {0}", res.error ?? t("błąd"));
      return false;
    }
    this.forces = this.forces.filter(
      (f) => !(f.area === area && f.index === index && (f.bit ?? null) === bit),
    );
    await this.refreshMemoryAfterForce();
    this.message = t("Zwolniono wymuszenie {0}", formatAddress({ area, index, bit: bit ?? undefined }));
    return true;
  }

  async releaseAllForces(): Promise<number> {
    if (typeof api.releaseAllForces !== "function") return 0;
    const res = await api.releaseAllForces();
    if (!res.ok) {
      this.problem = t("Nie udało się zwolnić wymuszeń: {0}", res.error ?? t("błąd"));
      return 0;
    }
    const removed = res.data ?? this.forces.length;
    this.forces = [];
    await this.refreshMemoryAfterForce();
    this.message = removed > 0 ? t("Zwolniono wymuszenia ({0})", removed) : t("Brak aktywnych wymuszeń");
    return removed;
  }

  /** Writes values into the memory; gives what went wrong. */
  async putValues(values: Seed[]): Promise<string[]> {
    const errors: string[] = [];
    for (const value of values) {
      const error = await this.setSeed(value);
      if (error) errors.push(`${formatAddress(value)}: ${error}`);
    }
    return errors;
  }

  protected async setSeed({ area, index, value }: Seed): Promise<string | null> {
    const res = await (() => {
      switch (area) {
        case "discrete":
          return api.setDiscrete(index, value !== 0);
        case "memory_bit":
          return api.setMemoryBit(index, value !== 0);
        case "holding":
          return api.setHolding(index, value);
        case "memory_word":
          return api.setMemoryWord(index, value);
        default:
          return Promise.resolve({ ok: false, error: t("cannot start with a value") });
      }
    })();
    return res.ok ? null : (res.error ?? t("not set"));
  }
}
