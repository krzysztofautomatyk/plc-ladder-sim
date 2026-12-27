/**
 * The question asked before unsaved edits are lost, rendered to HTML. Focus and
 * keys need a real window and are not covered here.
 */
import { describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
import UnsavedChangesDialog from "./UnsavedChangesDialog.svelte";

describe("UnsavedChangesDialog", () => {
  it("lists what will be lost and offers to go back before it offers to discard", () => {
    const labels = ["Program (niewyeksportowany)", "Tagi PLC (niezapisane)"];

    const html = render(UnsavedChangesDialog, {
      props: { labels, onAnswer: vi.fn() },
    }).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain('role="alertdialog"');
    expect([...html.matchAll(/<li[^>]*>([^<]*)<\/li>/g)].map((m) => m[1])).toEqual(labels);
    expect(
      [...html.matchAll(/<button[^>]*>\s*([^<]*?)\s*<\/button>/g)].map((m) => m[1])
    ).toEqual(["Wróć do edycji", "Odrzuć zmiany"]);
  });
});
