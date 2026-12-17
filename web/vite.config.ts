import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // The product catalog lives beside the web folder.
  server: { fs: { allow: [".."] } },
  // The comparison worker loads the simulator as a module.
  worker: { format: "es" },
  test: { environment: "jsdom", include: ["src/**/*.test.{ts,tsx}"] },
});
