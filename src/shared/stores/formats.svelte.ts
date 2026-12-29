/** In which format each variable is shown, saved with the project. It changes nothing in the program. */
import type { MenuRequest } from "../components/menu";
import { t } from "../i18n/index.svelte";
import { formatted, hasFormats, isFormat, typedValue, type ValueFormat } from "../lib/valueFormat";
import type { Address } from "../types";
import { plc } from "./plc.svelte";

export const FORMATS = "tia:formats";

class Formats {
  menu = $state.raw<MenuRequest | null>(null);
  private readonly all = $derived.by<Record<string, ValueFormat>>(() => {
    try {
      const kept: unknown = JSON.parse(plc.mainProgram.program.metadata?.[FORMATS] ?? "{}");
      return kept && typeof kept === "object" ? Object.fromEntries(Object.entries(kept).filter(([, f]) => isFormat(f))) : {};
    } catch {
      return {};
    }
  });

  /** A local variable has its name only within its block. */
  private key(name: string, block: string) {
    return (name.startsWith("#") ? `${block}${name}` : name).toLowerCase();
  }

  of(name: string, block = ""): ValueFormat | undefined {
    const key = this.key(name, block);
    return Object.hasOwn(this.all, key) ? this.all[key] : undefined;
  }

  show(value: string, type: string, name: string, block = ""): string {
    return hasFormats(type) ? formatted(value, type, this.of(name, block)) : value;
  }

  read(text: string, type: string, name: string, block = ""): string {
    return typedValue(text, type, this.of(name, block));
  }

  set(name: string, format: ValueFormat | undefined, block = "") {
    const { [this.key(name, block)]: _, ...rest } = this.all;
    const next = format ? { ...rest, [this.key(name, block)]: format } : rest;
    const main = plc.mainProgram.id;
    plc.programs = plc.programs.map((p) => {
      if (p.id !== main) return p;
      const { [FORMATS]: _old, ...metadata } = p.program.metadata ?? {};
      if (Object.keys(next).length) metadata[FORMATS] = JSON.stringify(next);
      return { ...p, program: { ...p.program, metadata } };
    });
    void plc.persistWorkspace();
  }

  /** A variable of the simple ladder by its place: tags and addresses have other names. */
  place = (at: Address) => `${at.area}:${at.index}`;

  /** The choice of the format at the pointer, with the value in each of them. */
  ask(e: MouseEvent, value: string, type: string, name: string, block = "", label = name) {
    if (hasFormats(type)) this.offer(e, value, type, label, this.of(name, block), (format) => this.set(name, format, block), true);
  }

  /** The same choice for a value that keeps its format in a place of its own. */
  offer(e: MouseEvent, value: string, type: string, name: string, now: ValueFormat | undefined, set: (format?: ValueFormat) => void, own = false) {
    e.preventDefault();
    e.stopPropagation();
    const item = (label: string, format?: ValueFormat) => ({
      label: `${label}: ${formatted(value, type, format)}`,
      checked: now === format,
      run: () => set(format),
    });
    const box = (e.currentTarget as Element).getBoundingClientRect();
    // Enter on a button has no place of the pointer.
    const [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [box.left, box.bottom];
    this.menu = {
      x,
      y,
      label: t("Format wartości {0}", name),
      sections: [{ title: `${name} · ${type}`, items: [...(own ? [item(t("Jak w sterowniku"))] : []), item(t("Dziesiętnie"), "dec"), item(t("Szesnastkowo"), "hex"), item(t("Binarnie"), "bin")] }],
    };
  }
}

export const formats = new Formats();
