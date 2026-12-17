import { expect, test } from "@playwright/test";
import { fake, screen, start } from "./camera";

test.use({ launchOptions: { args: fake }, permissions: ["camera"] });

test.describe("with the test pattern camera", () => {
  test("asks only after explaining", async ({ page }) => {
    await page.addInitScript(() => {
      const real = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      (window as unknown as { asked: number }).asked = 0;
      navigator.mediaDevices.getUserMedia = (c) => {
        (window as unknown as { asked: number }).asked++;
        return real(c);
      };
    });
    await page.goto("/#/camera");
    await expect(page.getByText(/video stays on this device/i)).toBeVisible();
    await page.waitForTimeout(500);
    expect(await page.evaluate(() => (window as unknown as { asked: number }).asked)).toBe(0);
    await page.getByRole("button", { name: "Use my camera" }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as { asked: number }).asked)).toBe(1);
  });

  test("nothing leaves the device @camera", async ({ page }, info) => {
    test.skip(info.project.name !== "desktop", "one run is enough");
    test.setTimeout(90_000);
    await start(page);
    const sent: string[] = [];
    page.on("request", (r) => sent.push(r.url()));
    await page.waitForTimeout(10_000);
    expect(sent).toEqual([]);
    await expect(screen(page)).not.toHaveAttribute("data-fps", "0");
  });

  test("no person says so", async ({ page }) => {
    await start(page);
    await expect(page.getByText("No one in view")).toBeVisible();
  });

  test("camera lost pauses the cart", async ({ page }) => {
    await start(page);
    await page.getByRole("button", { name: "Follow", exact: true }).click();
    await expect(screen(page)).toHaveAttribute("data-following", "true");
    await page.evaluate(() => {
      const track = (document.querySelector("video")!.srcObject as MediaStream).getVideoTracks()[0];
      track.stop();
      track.dispatchEvent(new Event("ended"));
    });
    await expect(page.getByRole("alert")).toHaveText(/camera stopped/i);
    await expect(screen(page)).toHaveAttribute("data-following", "false");
  });

  test("turning the phone pauses the cart and asks to re-tune the distance", async ({ page }) => {
    await start(page);
    await page.getByRole("button", { name: "Follow", exact: true }).click();
    await expect(screen(page)).toHaveAttribute("data-following", "true");
    // Chromium's fake camera cannot rotate, so swap the picture's shape the way a turned phone does.
    await page.locator("video").evaluate((v: HTMLVideoElement) => {
      const [w, h] = [v.videoWidth, v.videoHeight];
      Object.defineProperty(v, "videoWidth", { get: () => h });
      Object.defineProperty(v, "videoHeight", { get: () => w });
      v.dispatchEvent(new Event("resize"));
    });
    await expect(screen(page)).toHaveAttribute("data-following", "false");
    await expect(page.getByText(/phone turned/i)).toBeVisible();
  });

  test("turning the phone keeps the picture upright", async ({ page }, info) => {
    test.skip(info.project.name !== "phone", "phones only");
    await start(page);
    await page.setViewportSize({ width: 915, height: 412 });
    const video = page.locator("video");
    await expect(video).toBeInViewport({ ratio: 0.9 });
    const turn = await video.evaluate((v) => getComputedStyle(v).transform);
    expect(["none", "matrix(-1, 0, 0, 1, 0, 0)"]).toContain(turn);
  });

  test("refused camera offers the sample clip", async ({ page }) => {
    await page.addInitScript(() => {
      navigator.mediaDevices.getUserMedia = () => Promise.reject(new DOMException("denied", "NotAllowedError"));
    });
    await page.goto("/#/camera");
    await page.getByRole("button", { name: "Use my camera" }).click();
    await expect(page.getByText(/camera is blocked/i)).toBeVisible();
    await page.getByRole("button", { name: "Use the sample clip" }).click();
    await expect(screen(page)).toHaveAttribute("data-state", "running", { timeout: 45_000 });
    await expect(screen(page)).toHaveAttribute("data-source", "sample");
  });

  test("leaving the screen turns the camera off", async ({ page }) => {
    await start(page);
    await page.evaluate(() => {
      (window as unknown as { track: MediaStreamTrack }).track = (document.querySelector("video")!.srcObject as MediaStream).getVideoTracks()[0];
    });
    await page.getByRole("link", { name: "Store" }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as { track: MediaStreamTrack }).track.readyState)).toBe("ended");
  });
});
