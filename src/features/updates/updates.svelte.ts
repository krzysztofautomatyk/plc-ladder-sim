/**
 * Updates of the application: when to ask GitHub, what to tell the user and in
 * which order to download and install. The work itself is done by Rust, which
 * accepts only a package with a valid signature. Nothing is installed without a
 * click of the user.
 */
import { t } from "../../shared/i18n/index.svelte";
import { api } from "../../shared/ipc/api";
import type { UpdateInfo } from "../../shared/types";
import { unsaved } from "../../shared/stores/unsaved.svelte";

export type UpdatePolicy = "manual" | "notify" | "download";
export type UpdateStep = "idle" | "checking" | "current" | "available" | "downloading" | "ready" | "installing";

export const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;
export const REMIND_AFTER_MS = 24 * 60 * 60 * 1000;
/** Not at once: the window and the project come first. */
const FIRST_CHECK_MS = 5000;
const SETTINGS_KEY = "plc-sim-updates";

interface Settings {
  policy: UpdatePolicy;
  skipped: string;
  remindAt: number;
}

function load(): Settings {
  const settings: Settings = { policy: "notify", skipped: "", remindAt: 0 };
  try {
    const saved = JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "{}") as Partial<Settings>;
    if (saved.policy === "manual" || saved.policy === "download") settings.policy = saved.policy;
    if (typeof saved.skipped === "string") settings.skipped = saved.skipped;
    if (typeof saved.remindAt === "number") settings.remindAt = saved.remindAt;
  } catch {
    // No storage, or damaged: the defaults are safe.
  }
  return settings;
}

export class Updates {
  open = $state(false);
  step = $state<UpdateStep>("idle");
  info = $state<UpdateInfo | null>(null);
  error = $state("");
  received = $state(0);
  total = $state<number | null>(null);
  settings = $state<Settings>(load());

  /** A newer version that the user has neither skipped nor put off. */
  get announced(): string {
    const { info, step, settings } = this;
    if (!info || !["available", "downloading", "ready"].includes(step)) return "";
    if (info.version === settings.skipped || Date.now() < settings.remindAt) return "";
    return info.version;
  }

  /** Checks at start and every six hours, unless the user asks only by hand. */
  start(): () => void {
    const run = () => {
      if (this.settings.policy !== "manual") void this.check(false);
    };
    const first = setTimeout(run, FIRST_CHECK_MS);
    const timer = setInterval(run, CHECK_EVERY_MS);
    return () => {
      clearTimeout(first);
      clearInterval(timer);
    };
  }

  /** `byUser` shows errors; a check in the background stays quiet about them. */
  async check(byUser: boolean) {
    if (["checking", "downloading", "installing"].includes(this.step)) return;
    const before = this.step;
    this.step = "checking";
    this.error = "";
    const res = await api.checkUpdate();
    if (!res.ok) {
      this.step = before;
      if (byUser) this.error = t("Nie udało się sprawdzić aktualizacji: {0}", res.error);
      return;
    }
    if (!res.data) {
      this.info = null;
      this.step = "current";
      return;
    }
    // The package of this version is still in memory.
    const kept = before === "ready" && this.info?.version === res.data.version;
    this.info = res.data;
    this.step = kept ? "ready" : "available";
    if (byUser) this.save({ skipped: "", remindAt: 0 });
    else if (!kept && this.settings.policy === "download" && this.announced) await this.download();
  }

  async download() {
    if (this.step !== "available") return;
    this.step = "downloading";
    this.error = "";
    this.received = 0;
    this.total = null;
    const res = await api.downloadUpdate();
    if (res.ok) {
      this.step = "ready";
    } else {
      this.step = "available";
      this.error = t("Nie udało się pobrać aktualizacji: {0}", res.error);
    }
  }

  progress(downloaded: number, total: number | null) {
    this.received = downloaded;
    this.total = total;
  }

  /** Asks about unsaved edits first; the application restarts when it works. */
  async install() {
    if (this.step !== "ready") return;
    if (!(await unsaved.confirmDiscard())) return;
    this.step = "installing";
    this.error = "";
    await api.setUnsavedChanges(false);
    const res = await api.installUpdate();
    if (!res.ok) {
      this.step = "ready";
      this.error = t("Nie udało się zainstalować: {0}", res.error);
      await api.setUnsavedChanges(unsaved.anyDirty);
    }
  }

  setPolicy(policy: UpdatePolicy) {
    this.save({ policy });
  }

  skip() {
    if (this.info) this.save({ skipped: this.info.version });
    this.open = false;
  }

  later() {
    this.save({ remindAt: Date.now() + REMIND_AFTER_MS });
    this.open = false;
  }

  /** Opens the window; the menu also asks GitHub at once. */
  show(check = false) {
    this.open = true;
    if (check) void this.check(true);
  }

  private save(changed: Partial<Settings>) {
    this.settings = { ...this.settings, ...changed };
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(this.settings));
    } catch {
      // Kept for this session only.
    }
  }
}

export const updates = new Updates();
