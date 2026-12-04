import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["test/**/*.test.{ts,tsx}"],
    // The renderer has no DOM: tests run against the fake bridge in plain Node.
    environment: "node",
  },
});
