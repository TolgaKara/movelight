import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1430,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/target/**", "**/.cache/**"] },
  },
  build: {
    target: "safari16",
    // The content security policy does not allow data: addresses.
    assetsInlineLimit: 0,
    // The bridge build talks to a test server instead of Tauri, see src/lib/backend.ts.
    outDir: mode === "bridge" ? "dist-bridge" : "dist",
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
  },
}));
