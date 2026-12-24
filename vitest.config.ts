import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Frontend unit tests target logic, not rendering, so a lightweight Node
// environment keeps them fast. The Svelte plugin is here so tests can import the
// store (runes and element glyphs must compile); components are not unit-tested.
export default defineConfig({
  plugins: [svelte()],
  test: {
    include: ["src/**/*.{test,spec}.ts"],
    environment: "node",
    reporters: "default",
    coverage: {
      provider: "v8",
      // Scope coverage to the pure-logic modules that unit tests target
      // (Svelte components and the store are outside this scope; type-checking
      // and the Rust engine tests cover what the unit tests do not).
      include: [
        "src/features/ladder/lib/**/*.ts",
        "src/features/ladder/elements/_shared/id.ts",
        "src/shared/lib/demoProgram.ts",
      ],
      exclude: ["src/**/*.test.ts", "src/**/*.d.ts"],
      reporter: ["text-summary", "lcov"],
    },
  },
});
