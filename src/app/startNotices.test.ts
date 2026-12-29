import { expect, test, vi } from "vitest";
import { api } from "../shared/ipc/api";
import { messages } from "../shared/stores/messages.svelte";
import { tellStartNotices } from "./startNotices";

test("a crash and a damaged file are told as problems, a good start is not", async () => {
  const ask = vi.spyOn(api, "getStartNotices");
  ask.mockResolvedValue({ ok: true, data: { recovered: [], crash: null } });
  await tellStartNotices();
  expect(messages.unread).toBe(0);

  ask.mockResolvedValue({ ok: true, data: { recovered: ["workspace.json"], crash: "/logs/crash-1.txt" } });
  await tellStartNotices();
  expect(messages.unread).toBe(2);
});
