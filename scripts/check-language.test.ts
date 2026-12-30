/**
 * The window changes its language without being built anew, so no component may read a text only once: a constant with
 * `t(...)` has to be a `$derived`, and a table at the top of a module goes through `perLanguage`.
 */
import { readdirSync, readFileSync } from "node:fs";
import ts from "typescript";
import { expect, it } from "vitest";

/** Texts of `code` that are read when the script runs, outside of every function. */
function readOnce(code: string): string[] {
  const file = ts.createSourceFile("a.ts", code, ts.ScriptTarget.Latest, true);
  const found: string[] = [];
  const walk = (node: ts.Node) => {
    if (ts.isFunctionLike(node)) return;
    if (ts.isCallExpression(node)) {
      const name = node.expression.getText();
      if (/^\$(derived|effect)|^perLanguage$/.test(name)) return;
      // A default of a property is read when a dialog opens, and a dialog covers the menu with the languages.
      if (/^(t|localeTag)$/.test(name) && !ts.isBindingElement(node.parent)) found.push(node.getText());
    }
    ts.forEachChild(node, walk);
  };
  walk(file);
  return found;
}

it("finds a text that is read once", () => {
  expect(readOnce('const A = [t("x")]; const B = $derived(t("y")); const c = () => t("z");')).toEqual(['t("x")']);
});

it("no text stays in the old language", () => {
  const files = readdirSync("src", { recursive: true, encoding: "utf8" }).filter((f) => /\.(ts|svelte)$/.test(f) && !/\.test\.ts$/.test(f));
  const wrong = files.flatMap((f) => {
    const text = readFileSync(`src/${f}`, "utf8");
    const scripts = f.endsWith(".svelte") ? [...text.matchAll(/<script[^>]*>([^]*?)<\/script>/g)].map((m) => m[1]!) : [text];
    return scripts.flatMap(readOnce).map((call) => `${f}: ${call}`);
  });
  expect(wrong).toEqual([]);
});
