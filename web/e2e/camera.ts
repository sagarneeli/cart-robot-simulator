import { expect, type Page } from "@playwright/test";

// Chromium's fake camera: a moving test pattern with nobody in it, or a recorded clip.
const gpu = process.platform === "darwin" ? ["--use-angle=metal"] : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
export const fake = ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream", ...gpu, "--ignore-gpu-blocklist"];

export const screen = (page: Page) => page.getByRole("main");

export async function start(page: Page) {
  await page.goto("/#/camera");
  await page.getByRole("button", { name: "Use my camera" }).click();
  await expect(screen(page)).toHaveAttribute("data-state", "running", { timeout: 45_000 });
}
