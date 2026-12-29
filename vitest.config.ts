import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Frontend unit tests target logic, so a lightweight Node environment keeps them
// fast. The Svelte plugin is here so tests can import the store (runes and element
// glyphs must compile). A component can be rendered to HTML with `render` from
// `svelte/server` (see src/features/memory/MemoryView.test.ts), but such a test
// checks neither clicks nor appearance.
export default defineConfig({
  plugins: [svelte()],
  define: { __BUILD__: JSON.stringify({ commit: "0123456789abcdef", changed: false, date: "2026-12-27T10:00:00Z" }) },
  test: {
    include: ["src/**/*.{test,spec}.ts", "scripts/**/*.test.ts"],
    environment: "node",
    reporters: "default",
    // Tests that reset modules import the store or the whole App inside the test.
    // That takes seconds on a busy machine, so the default 5 s is too tight.
    testTimeout: 30_000,
    coverage: {
      provider: "v8",
      // Scope coverage to the pure-logic modules that unit tests target
      // (Svelte components and the store are outside this scope; type-checking
      // and the Rust engine tests cover what the unit tests do not).
      include: [
        "src/features/ladder/lib/**/*.ts",
        "src/shared/ladder/**/*.ts",
        "src/shared/project/**/*.ts",
        "src/shared/samples/**/*.ts",
      ],
      exclude: ["src/**/*.test.ts", "src/**/*.d.ts"],
      reporter: ["text-summary", "lcov"],
    },
  },
});
