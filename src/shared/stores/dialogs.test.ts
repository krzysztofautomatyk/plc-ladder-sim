import { afterEach, describe, expect, it } from "vitest";
import { dialogs } from "./dialogs.svelte";

const question = { title: "Usunąć?", text: "Tego nie cofniesz.", confirmLabel: "Usuń" };

describe("questions in place of window.confirm and window.prompt", () => {
  afterEach(() => dialogs.cancel());

  it("resolves with the answer and closes", async () => {
    const answer = dialogs.confirm(question);
    expect(dialogs.current?.ask.title).toBe("Usunąć?");
    dialogs.reply(true);
    expect(await answer).toBe(true);
    expect(dialogs.current).toBeNull();
  });

  it("gives the typed text, or null for Cancel", async () => {
    const typed = dialogs.prompt({ title: "Nazwa", label: "Nazwa" });
    dialogs.reply("Pompa");
    expect(await typed).toBe("Pompa");
    const cancelled = dialogs.prompt({ title: "Nazwa", label: "Nazwa" });
    dialogs.reply(null);
    expect(await cancelled).toBeNull();
  });

  it("answers no to a question that another one replaces", async () => {
    const first = dialogs.confirm(question);
    const second = dialogs.confirm(question);
    expect(await first).toBe(false);
    dialogs.reply(true);
    expect(await second).toBe(true);
  });
});
