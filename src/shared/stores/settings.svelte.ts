/**
 * Settings of the application on this computer. The theme is kept with the workspace, the language in `i18n`, the
 * shortcuts and the size of the window in stores of their own; the Settings window shows all of them.
 */
const STORE = "plc-sim-settings";

export const AUTO_SAVE_SECONDS = [15, 30, 60, 300] as const;
export const RECOVERY_SECONDS = [5, 15, 30, 60] as const;

export interface AppSettings {
  /** The project is saved by itself; blocks that are not applied are not part of it. */
  autoSave: boolean;
  autoSaveSeconds: number;
  /** What is typed in S7 blocks and not applied yet is copied to the disk. */
  recovery: boolean;
  recoverySeconds: number;
}

export const DEFAULT_SETTINGS: AppSettings = { autoSave: true, autoSaveSeconds: 15, recovery: true, recoverySeconds: 5 };

/** What was kept, with the usual value for everything that is missing or makes no sense. */
export function readSettings(text: string | null): AppSettings {
  let kept: Partial<Record<keyof AppSettings, unknown>> = {};
  try {
    const found: unknown = JSON.parse(text ?? "{}");
    if (found && typeof found === "object") kept = found;
  } catch {
    // Damaged: the usual settings are safe.
  }
  const flag = (value: unknown, usual: boolean) => (typeof value === "boolean" ? value : usual);
  const oneOf = (value: unknown, all: readonly number[], usual: number) => (all.includes(value as number) ? (value as number) : usual);
  return {
    autoSave: flag(kept.autoSave, DEFAULT_SETTINGS.autoSave),
    autoSaveSeconds: oneOf(kept.autoSaveSeconds, AUTO_SAVE_SECONDS, DEFAULT_SETTINGS.autoSaveSeconds),
    recovery: flag(kept.recovery, DEFAULT_SETTINGS.recovery),
    recoverySeconds: oneOf(kept.recoverySeconds, RECOVERY_SECONDS, DEFAULT_SETTINGS.recoverySeconds),
  };
}

class Settings {
  now = $state.raw<AppSettings>(readSettings(typeof localStorage === "undefined" ? null : localStorage.getItem(STORE)));

  change(more: Partial<AppSettings>) {
    this.now = { ...this.now, ...more };
    try {
      localStorage.setItem(STORE, JSON.stringify(this.now));
    } catch {
      // The choice then holds until the window closes.
    }
  }
}

export const settings = new Settings();
