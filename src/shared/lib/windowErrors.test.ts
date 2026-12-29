import { expect, test, vi } from "vitest";
import { api } from "../ipc/api";
import { logWindowErrors } from "./windowErrors";

test("errors of the window reach the log, but not without end", () => {
  const log = vi.spyOn(api, "logWindowError").mockResolvedValue({ ok: true, data: null });
  const target = new EventTarget() as unknown as Window;
  const stop = logWindowErrors(target);
  const fail = (error: unknown) => target.dispatchEvent(Object.assign(new Event("error"), { error }));

  fail(new Error("boom"));
  expect(log.mock.calls[0]![0]).toContain("boom");
  target.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason: "no disk" }));
  expect(log).toHaveBeenLastCalledWith("no disk");

  for (let n = 0; n < 200; n++) fail("again");
  expect(log).toHaveBeenCalledTimes(50);
  stop();
  fail("after the end");
  expect(log).toHaveBeenCalledTimes(50);
});
