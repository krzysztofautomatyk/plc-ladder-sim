import { execFileSync } from "node:child_process";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;

/** Facts of the build, for the About window. */
function buildFacts() {
  const git = (...args: string[]) => {
    try {
      return execFileSync("git", args, { stdio: ["ignore", "pipe", "ignore"] }).toString().trim();
    } catch {
      return "";
    }
  };
  // Without git, as in a source archive, the commit stays empty.
  // The licence list is collected again for a release, which changes no code.
  const changed =
    git("status", "--porcelain", "--untracked-files=no", "--", ".", ":!src/assets/third-party-licenses.json") !== "";
  return {
    commit: git("rev-parse", "HEAD") || process.env.GITHUB_SHA || "",
    changed,
    date: new Date().toISOString(),
  };
}

export default defineConfig({
  plugins: [svelte()],
  define: { __BUILD__: JSON.stringify(buildFacts()) },
  clearScreen: false,
  server: {
    port: 1500,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari14",
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
