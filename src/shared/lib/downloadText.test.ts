import { beforeEach, describe, expect, it, vi } from "vitest";

const saveTextFile = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("../ipc/api", () => ({ api: { saveTextFile } }));

beforeEach(() => {
  vi.resetAllMocks();
  vi.useFakeTimers();
});

describe("downloadText in the app", () => {
  it("says where the file is, and takes the notice away later", async () => {
    const { downloadText } = await import("./downloadText");
    const { savedFile } = await import("../stores/savedFile.svelte");
    const file = { name: "a.json", path: "/d/a.json", unchanged: false };
    saveTextFile.mockResolvedValue({ ok: true, data: file });
    expect(await downloadText("a.json", "x")).toBe(true);
    expect(savedFile.file).toEqual(file);
    vi.advanceTimersByTime(20_000);
    expect(savedFile.file).toBeNull();
  });

  it("keeps the notice of a failure until it is closed", async () => {
    const { downloadText } = await import("./downloadText");
    const { savedFile } = await import("../stores/savedFile.svelte");
    saveTextFile.mockResolvedValue({ ok: false, error: "disk full" });
    expect(await downloadText("a.json", "x")).toBe(false);
    vi.advanceTimersByTime(60_000);
    expect(savedFile.error).toBe("a.json: disk full");
    savedFile.hide();
    expect(savedFile.error).toBe("");
  });
});
