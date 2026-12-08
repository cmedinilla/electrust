import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

/**
 * Builds the app as ONE self-contained ES module (`dist/app.js`) that deno_core
 * loads with `load_main_es_module_from_code`. There is no DOM, no index.html and no
 * module loader on the native side, so everything (React included) is bundled.
 *
 * Files in `public/` (bundled fonts) are copied next to `app.js`: `registerFont` paths
 * are relative to the bundle's directory.
 *
 * `pnpm dev` runs `vite build --watch --mode development`: an unminified dev build
 * that is rewritten on every change (native hot-reload is TASKS.md Phase 5).
 */
export default defineConfig(({ mode }) => {
  const dev = mode === "development";
  return {
    plugins: [react({ jsxImportSource: "@electrust/react-renderer" })],
    define: {
      // React picks its dev/prod build from this; there is no `process` in V8.
      "process.env.NODE_ENV": JSON.stringify(dev ? "development" : "production"),
    },
    publicDir: "public",
    build: {
      target: "es2023",
      copyPublicDir: true,
      outDir: "dist",
      emptyOutDir: true,
      minify: !dev,
      sourcemap: true,
      lib: {
        entry: "src/main.tsx",
        formats: ["es"],
        fileName: () => "app.js",
      },
    },
  };
});
