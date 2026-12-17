import { expect, test, type Page } from "@playwright/test";

async function tick(page: Page) {
  return Number(await page.getByTestId("store").getAttribute("data-tick"));
}

test("each driver finishes a 20-second walk, on the same walk, with the page still drawing", async ({ page }, info) => {
  test.skip(info.project.name !== "desktop", "one engine run is enough");
  test.skip(!!process.env.BASE_URL, "imports the dev server's modules; the UI comparison test covers built sites");
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
  const result = await page.evaluate(async () => {
    // The page's own modules, served by the dev server.
    const load = (path: string) => import(/* @vite-ignore */ path);
    const engine: typeof import("../src/sim/engine") = await load("/src/sim/engine.ts");
    const { compareWalk }: typeof import("../src/sim/compare") = await load("/src/sim/compare.ts");
    await engine.loadEngine();
    const sim = engine.openWalk(7, "busy", "astar");
    sim.advance(1000);
    const walk = sim.record();
    sim.free();
    let frames = 0;
    let counting = true;
    const count = () => {
      frames++;
      if (counting) requestAnimationFrame(count);
    };
    requestAnimationFrame(count);
    const started = performance.now();
    const runs = await compareWalk(walk, () => {});
    const took = performance.now() - started;
    counting = false;
    const same = runs.every((r) => r.shopper.length === runs[0].shopper.length && r.shopper.every((v, i) => v === runs[0].shopper[i]));
    return { drivers: runs.map((r) => r.driver), steps: runs.map((r) => r.steps), same, frames, took };
  });
  expect(result.drivers).toEqual(["astar", "dijkstra", "bug2"]);
  expect(result.steps).toEqual([1000, 1000, 1000]);
  expect(result.same).toBe(true);
  // The page keeps drawing while the comparison runs off the main thread.
  expect(result.frames).toBeGreaterThan((result.took / 1000) * 20);
});

test("compare on your walk shows each driver's path and numbers @speed", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(150);
  await page.getByRole("button", { name: "Compare" }).click();
  const dialog = page.getByRole("dialog", { name: /your walk/i });
  await expect(dialog).toBeVisible();
  for (const name of ["A*", "Dijkstra", "Bug2"]) {
    await expect(dialog.getByRole("row", { name: new RegExp("^" + name.replace("*", "\\*")) })).toBeVisible({ timeout: 15000 });
  }
  await expect(dialog).toContainText(/still training/i);
  await expect(dialog.getByRole("img", { name: /paths/i })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
});

test("typed commands show and use the nearest command", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
  const box = page.getByRole("textbox", { name: "Tell the cart" });
  await box.fill("please stay a bit closer");
  await box.press("Enter");
  await expect(page.getByTestId("store")).toHaveAttribute("data-command", "closer");
  await expect(page.getByText(/heard: stay closer/i)).toBeVisible();
  await box.fill("sing");
  await box.press("Enter");
  await expect(page.getByText(/follow me, wait, stay closer, stay back, keep left or keep right/i)).toBeVisible();
  await expect(page.getByTestId("store")).toHaveAttribute("data-command", "closer");
});

test("links restore the store, crowd and driver", async ({ page }) => {
  await page.goto("/?seed=12&crowd=busy&driver=bug2");
  const store = page.getByTestId("store");
  await expect(store).toHaveAttribute("data-seed", "12");
  await expect(store).toHaveAttribute("data-crowd", "busy");
  await expect(page.getByRole("combobox", { name: "Driver" })).toHaveValue("bug2");
  // Changing a menu updates the address, so the address bar is the link.
  await page.getByRole("combobox", { name: "Crowd" }).selectOption("empty");
  await expect(page).toHaveURL(/crowd=empty/);
});

test("a broken link opens the default store", async ({ page }) => {
  await page.goto("/?seed=banana&crowd=packed&driver=robot");
  const store = page.getByTestId("store");
  await expect(store).toHaveAttribute("data-seed", "7");
  await expect(store).toHaveAttribute("data-crowd", "normal");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
});
