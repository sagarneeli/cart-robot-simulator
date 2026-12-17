import { defineConfig } from "@playwright/test";

const sizes = {
  desktop: { width: 1440, height: 900 },
  tablet: { width: 1024, height: 768 },
  phone: { width: 412, height: 915 },
};
const gpu = process.platform === "darwin" ? ["--use-angle=metal"] : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

export default defineConfig({
  testDir: "e2e",
  timeout: 60_000,
  expect: { timeout: 15_000 },
  retries: process.env.CI ? 1 : 0,
  // CI machines have two processors and draw 3D in software, so tests take turns there.
  workers: process.env.CI ? 1 : 3,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [["github"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: process.env.BASE_URL ?? "http://localhost:5180",
    trace: "retain-on-failure",
    // CI runs every size in both themes: THEME=dark npx playwright test
    colorScheme: process.env.THEME === "dark" ? "dark" : "light",
    launchOptions: { args: [...gpu, "--ignore-gpu-blocklist"] },
  },
  webServer: process.env.BASE_URL
    ? undefined
    : { command: "npm run dev -- --port 5180 --strictPort", port: 5180, reuseExistingServer: true },
  projects: Object.entries(sizes).map(([name, viewport]) => ({
    name,
    use: { viewport, hasTouch: name !== "desktop", isMobile: name === "phone" },
  })),
});
