import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  root: path.resolve(import.meta.dirname, "ui"),
  publicDir: path.resolve(import.meta.dirname, "public"),
  plugins: [react()],
  clearScreen: false,
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "ui/src")
    }
  },
  server: {
    host: "127.0.0.1",
    port: 1430,
    strictPort: true
  },
  preview: {
    host: "127.0.0.1",
    port: 1430,
    strictPort: true
  },
  build: {
    outDir: path.resolve(import.meta.dirname, "dist"),
    emptyOutDir: true,
    target: "es2022"
  }
});
