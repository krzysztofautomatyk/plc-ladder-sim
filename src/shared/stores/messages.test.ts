import { beforeEach, describe, expect, it } from "vitest";
import { messages } from "./messages.svelte";
import { plc } from "./plc.svelte";

describe("messages", () => {
  beforeEach(() => {
    messages.clear();
    messages.open = false;
  });

  it("tells what went wrong apart from what went well, and keeps both", () => {
    plc.message = "saved";
    expect(messages.shown?.problem).toBe(false);
    plc.problem = "not saved";
    expect([plc.message, messages.shown?.problem, messages.unread]).toEqual(["not saved", true, 1]);
    plc.message = "";
    expect(messages.shown).toBeNull();
    expect(messages.list.map((m) => m.text)).toEqual(["not saved", "saved"]);
  });

  it("counts a text that comes again instead of a list full of it", () => {
    for (let i = 0; i < 5; i++) plc.problem = "no connection";
    expect(messages.list).toHaveLength(1);
    expect(messages.list[0]?.times).toBe(5);
    for (let i = 0; i < 150; i++) plc.message = `line ${i}`;
    expect(messages.list).toHaveLength(100);
  });

  it("has nothing unread once the list was open", () => {
    plc.problem = "a";
    messages.toggle();
    plc.problem = "b";
    expect(messages.unread).toBe(0);
  });
});
