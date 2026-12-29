/** Facts for the About window and the text that goes into a bug report. */
import { perLanguage, t } from "../../shared/i18n/index.svelte";
import type { AppInfo, SimStatus } from "../../shared/types";

export interface Build {
  commit: string;
  changed: boolean;
  date: string;
}

const OS: Record<string, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };
const ARCH = perLanguage((): Record<string, string> => ({ x86_64: t("64-bit (x64)"), aarch64: t("64-bit (ARM)"), x86: "32-bit" }));

export const commitText = (build: Build) =>
  build.commit ? build.commit.slice(0, 7) + (build.changed ? t(" + lokalne zmiany") : "") : "nieznany";

export const dateText = (build: Build) => build.date.slice(0, 16).replace("T", " ") + " UTC";

export const systemText = (info: AppInfo) =>
  `${OS[info.os] ?? info.os}, ${ARCH()[info.arch] ?? info.arch}`;

/** No path and no name of the user: this text goes to a public page. */
export function reportText(info: AppInfo | null, build: Build, status: SimStatus | null): string {
  const lines = [
    `PLC Ladder Simulator Pro ${info?.version ?? "?"}${info?.debug ? " (debug)" : ""}`,
    t("Build: {0}, {1}", commitText(build), dateText(build)),
  ];
  if (info) {
    lines.push(`System: ${systemText(info)}`);
    lines.push(`Tauri ${info.tauri_version}, webview ${info.webview_version ?? "?"}`);
  }
  if (status) lines.push(t("Engine: {0}, cycle {1} ms, fault {2}", status.run_state, status.cycle_ms, status.fault_code));
  return lines.join("\n");
}
