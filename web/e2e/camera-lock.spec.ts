import { expect, test } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { fake, screen, start } from "./camera";

// A 10 s recording: one walker, and between 3 s and 7 s a larger, differently dressed person on the right.
const clip = fileURLToPath(new URL("fixtures/two-people.mjpeg", import.meta.url));
test.use({ launchOptions: { args: [...fake, `--use-file-for-fake-video-capture=${clip}`] }, permissions: ["camera"] });

test.describe("with a recorded clip of two people", () => {
  test("keeps the lock when a second person walks through @camera", async ({ page }, info) => {
    test.skip(info.project.name !== "desktop", "one run is enough");
    test.setTimeout(90_000);
    await start(page);
    // A slow machine can first see the clip while both people are in it; the lock must start on the walker alone.
    await expect
      .poll(() => screen(page).evaluate((m) => m.dataset.people === "1" && m.dataset.targetX !== undefined && m.dataset.targetX !== ""), {
        message: "locked onto the walker while alone",
        timeout: 30_000,
      })
      .toBe(true);
    let both = 0;
    for (let i = 0; i < 120; i++) {
      const [people, x] = await screen(page).evaluate((m) => [Number(m.dataset.people), Number(m.dataset.targetX)]);
      if (people === 2) {
        both++;
        expect(x, "the lock stayed on the first walker, left of the newcomer").toBeLessThan(0.55);
      }
      await page.waitForTimeout(100);
    }
    expect(both, "the clip showed two people at once").toBeGreaterThan(5);
  });
});
