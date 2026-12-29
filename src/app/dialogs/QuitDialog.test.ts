/**
 * The question asked by File → Zakończ, rendered to HTML. Focus and keys need a
 * real window and are not covered here.
 */
import { describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
import QuitDialog from "./QuitDialog.svelte";

const buttons = (html: string) =>
  [...html.matchAll(/<button[^>]*>\s*([^<]*?)\s*<\/button>/g)].map((m) => m[1]);

describe("QuitDialog", () => {
  it("asks before closing a clean project and offers Cancel before Quit", () => {
    const html = render(QuitDialog, {
      props: { onCancel: vi.fn(), onConfirm: vi.fn() },
    }).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain('role="alertdialog"');
    expect(html).toContain("Zakończyć aplikację?");
    expect(html).toContain("Czy na pewno zakończyć PLC Ladder Simulator Pro?");
    expect(buttons(html)).toEqual(["Anuluj", "Zakończ"]);
  });

  it("names unsaved edits and warns that closing loses them", () => {
    const labels = ["Program PLC (niezapisany)", "Tagi PLC (niezapisane)"];

    const html = render(QuitDialog, {
      props: { labels, onCancel: vi.fn(), onConfirm: vi.fn() },
    }).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain("Masz niezapisane zmiany, które zostaną utracone:");
    expect([...html.matchAll(/<li[^>]*>([^<]*)<\/li>/g)].map((m) => m[1])).toEqual(labels);
    expect(buttons(html)).toEqual(["Anuluj", "Zakończ bez zapisywania"]);
  });
});
