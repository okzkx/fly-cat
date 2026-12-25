import path from "node:path";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "ui/src")
    }
  },
  test: {
    environment: "jsdom",
    include: ["ui/tests/**/*.test.{ts,tsx}"],
    globals: false
  }
});
