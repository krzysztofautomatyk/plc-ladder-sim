import { describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
import type { AppInfo } from "../../shared/types";
import licences from "../../assets/third-party-licenses.json";
import { commitText, reportText } from "./aboutText";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {}, listenScanTick: vi.fn(), listenMemory: vi.fn(), listenFault: vi.fn(),
}));

const info: AppInfo = {
  version: "1.1.0", tauri_version: "2.11.5", webview_version: "143.0", os: "windows", arch: "x86_64",
  debug: false, data_folder: "C:\\Users\\Jan\\AppData\\Roaming\\com.plc-ladder-sim.pro",
};
const build = { commit: "0123456789abcdef", changed: false, date: "2026-12-27T10:00:00.000Z" };

describe("the About window", () => {
  it("shows the build, the links and what the app is not", async () => {
    const { default: AboutDialog } = await import("./AboutDialog.svelte");
    const html = render(AboutDialog, { props: { onClose: vi.fn() } }).body;
    for (const text of ["0123456", "2026-12-27 10:00 UTC", "Zgłoś problem", "Nowe wersje", "Nie jest certyfikowanym"]) {
      expect(html).toContain(text);
    }
  });

  it("gives a report without paths, because it goes to a public page", () => {
    const text = reportText(info, build, null);
    expect(text).toBe(
      "PLC Ladder Simulator Pro 1.1.0\nBuild: 0123456, 2026-12-27 10:00 UTC\nSystem: Windows, 64-bit (x64)\nTauri 2.11.5, webview 143.0",
    );
    expect(text).not.toContain("Jan");
  });

  it("says when a build is not the commit it names", () => {
    expect(commitText({ ...build, changed: true })).toBe("0123456 + lokalne zmiany");
    expect(commitText({ ...build, commit: "" })).toBe("nieznany");
  });

  it("has a licence text for every library", () => {
    expect(licences.packages.length).toBeGreaterThan(300);
    const names = licences.packages.map((p) => p.name);
    for (const name of ["rmcp", "tauri", "tokio-modbus", "svelte", "@tauri-apps/api", "@siemens/ix-icons (18 icons)", "ISO 7010 signs (14 drawings)"]) expect(names).toContain(name);
    for (const p of licences.packages) {
      expect(p.license, p.name).toBeTruthy();
      expect(p.texts.length, p.name).toBeGreaterThan(0);
      for (const text of p.texts) expect(licences.texts[text]?.length, p.name).toBeGreaterThan(50);
    }
  });
});
