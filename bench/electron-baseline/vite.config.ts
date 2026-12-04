import { fileURLToPath } from "node:url";

import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const runtime = fileURLToPath(new URL("./src/dom-jsx-runtime.ts", import.meta.url));

export default defineConfig({
  // Electron loads the page from disk, so asset URLs must be relative.
  base: "./",
  plugins: [react({ jsxImportSource: "@electrust/react-renderer" })],
  resolve: {
    alias: {
      "@electrust/react-renderer/jsx-runtime": runtime,
      "@electrust/react-renderer/jsx-dev-runtime": runtime,
    },
    // The demo's sources live in packages/app-ui, which has its own React: force one copy.
    dedupe: ["react", "react-dom"],
  },
  build: { outDir: "dist", emptyOutDir: true, target: "chrome120" },
});
