import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  checkUpdate: vi.fn(),
  downloadUpdate: vi.fn(),
  installUpdate: vi.fn(),
  setUnsavedChanges: vi.fn(),
}));
const unsaved = vi.hoisted(() => ({ confirmDiscard: vi.fn(), anyDirty: false }));
vi.mock("../../shared/ipc/api", () => ({ api }));
vi.mock("../../shared/stores/unsaved.svelte", () => ({ unsaved }));

import { Updates } from "./updates.svelte";

const found = { ok: true, data: { version: "9.0.0", current_version: "1.3.0", notes: "" } };
const done = { ok: true, data: null };

beforeEach(() => {
  vi.resetAllMocks();
  api.checkUpdate.mockResolvedValue(found);
  api.downloadUpdate.mockResolvedValue(found);
  api.installUpdate.mockResolvedValue(done);
  api.setUnsavedChanges.mockResolvedValue(done);
  unsaved.confirmDiscard.mockResolvedValue(true);
});

describe("updates", () => {
  it("only tells about a new version by default", async () => {
    const u = new Updates();
    await u.check(false);
    expect(u.step).toBe("available");
    expect(u.announced).toBe("9.0.0");
    expect(api.downloadUpdate).not.toHaveBeenCalled();
    expect(api.installUpdate).not.toHaveBeenCalled();
  });

  it("downloads by itself when asked to, but never installs", async () => {
    const u = new Updates();
    u.setPolicy("download");
    await u.check(false);
    expect(u.step).toBe("ready");
    expect(api.installUpdate).not.toHaveBeenCalled();
  });

  it("stays quiet about a skipped or put off version until the user asks", async () => {
    const u = new Updates();
    await u.check(false);
    u.skip();
    expect(u.announced).toBe("");
    await u.check(true);
    expect(u.announced).toBe("9.0.0");
    u.later();
    expect(u.announced).toBe("");
  });

  it("does not install when the user keeps the unsaved edits", async () => {
    const u = new Updates();
    await u.check(false);
    await u.download();
    unsaved.confirmDiscard.mockResolvedValue(false);
    await u.install();
    expect(api.installUpdate).not.toHaveBeenCalled();
    expect(u.step).toBe("ready");
  });

  it("shows why a failed install did not happen", async () => {
    const u = new Updates();
    await u.check(false);
    await u.download();
    api.installUpdate.mockResolvedValue({ ok: false, error: "no rights" });
    await u.install();
    expect(u.step).toBe("ready");
    expect(u.error).toContain("no rights");
  });

  it("hides errors of a background check and shows those of a manual one", async () => {
    api.checkUpdate.mockResolvedValue({ ok: false, error: "offline" });
    const u = new Updates();
    await u.check(false);
    expect(u.error).toBe("");
    await u.check(true);
    expect(u.error).toContain("offline");
  });
});
