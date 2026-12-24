import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: {
    environment: "jsdom",
    setupFiles: "./src/tests/setup.ts",
    globals: true,
    coverage: {
      provider: "v8",
      include: ["src/**"],
      exclude: ["src/tests/**", "src/**/*.test.*", "src/vite-env.d.ts"],
      thresholds: {
        statements: 78,
        branches: 73,
        functions: 73,
        lines: 80,
      },
    },
  },
});
