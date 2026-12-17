import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

/** The simulator's step count, published on the store element for tests. */
async function tick(page: Page) {
  return Number(await page.getByTestId("store").getAttribute("data-tick"));
}

async function cartAt(page: Page) {
  return (await page.getByTestId("store").getAttribute("data-cart")) ?? "";
}

test("the store moves within two seconds @speed", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("img", { name: /3D store/ })).toBeVisible();
  // The target is 2 s on real hardware. CI draws 3D in software, so it sets a looser alarm with MOVE_WITHIN_MS.
  await expect.poll(() => tick(page), { timeout: Number(process.env.MOVE_WITHIN_MS ?? 2000) }).toBeGreaterThan(0);
  const status = page.getByRole("status");
  await expect(status).toContainText(/following|looking/i);
});

test("a key press takes over", async ({ page }, info) => {
  test.skip(info.project.name !== "desktop", "keyboard walking is a desktop journey");
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
  await page.keyboard.down("ArrowUp");
  await expect(page.getByTestId("store")).toHaveAttribute("data-driver-mode", "you");
  await page.keyboard.up("ArrowUp");
});

test("a hidden tab pauses the walk", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
  await page.evaluate(() => {
    Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true });
    Object.defineProperty(document, "hidden", { value: true, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
  });
  // The page reports its step count four times a second; let one report land first.
  await page.waitForTimeout(400);
  const before = await tick(page);
  await page.waitForTimeout(1500);
  // 0.1 s of walk is 5 steps.
  expect((await tick(page)) - before).toBeLessThan(5);
});

test("the 3D view comes back after a lost context", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Pause" }).click();
  const where = await cartAt(page);
  const lost = await page.evaluate(() => {
    const canvas = document.querySelector("canvas")!;
    const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl"))!;
    const ext = gl.getExtension("WEBGL_lose_context")!;
    ext.loseContext();
    return new Promise<boolean>((done) => setTimeout(() => (ext.restoreContext(), done(true)), 300));
  });
  expect(lost).toBe(true);
  await expect(page.getByTestId("store")).toHaveAttribute("data-context", "ok");
  expect(await cartAt(page)).toBe(where);
  const drawn = await page.evaluate(
    () => new Promise<number>((done) => requestAnimationFrame(() => done(Number(document.querySelector("[data-frames]")?.getAttribute("data-frames"))))),
  );
  expect(drawn).toBeGreaterThan(0);
});

test("a 3D view that never comes back offers a restart", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
  await page.evaluate(() => {
    const canvas = document.querySelector("canvas")!;
    const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl"))!;
    gl.getExtension("WEBGL_lose_context")!.loseContext();
  });
  const alert = page.getByRole("alert").filter({ hasText: /3D view stopped/ });
  await expect(alert).toBeVisible({ timeout: 5000 });
  await expect(page.getByRole("status")).toContainText(/paused/i);
  await alert.getByRole("button", { name: "Restart the 3D view" }).click();
  await expect(page.getByTestId("store")).toHaveAttribute("data-context", "ok");
  await expect(alert).toBeHidden();
  const before = await tick(page);
  await expect.poll(() => tick(page)).toBeGreaterThan(before);
  await expect.poll(() => page.evaluate(() => Number(document.querySelector("[data-frames]")?.getAttribute("data-frames")))).toBeGreaterThan(0);
});

test("works from the keyboard", async ({ page }, info) => {
  test.skip(info.project.name !== "desktop", "keyboard journey");
  await page.goto("/");
  await page.keyboard.press("Tab");
  const driver = page.getByRole("combobox", { name: "Driver" });
  await driver.focus();
  await driver.selectOption("dijkstra");
  await expect(page.getByRole("status")).toContainText(/Dijkstra/);
  await page.getByRole("combobox", { name: "View" }).selectOption("above");
  await expect(page.getByTestId("store")).toHaveAttribute("data-view", "above");
  await page.getByRole("combobox", { name: "Crowd" }).selectOption("busy");
  await expect(page.getByTestId("store")).toHaveAttribute("data-crowd", "busy");
  await page.keyboard.press("p");
  await expect(page.getByRole("status")).toContainText(/paused/i);
  await page.keyboard.press("p");
  await expect(page.getByRole("status")).not.toContainText(/paused/i);
  await page.keyboard.press("Escape");
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByTestId("store")).toHaveAttribute("data-driver-mode", "you");
});

test("reduced motion skips the glide and waits", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await expect(page.getByRole("img", { name: /3D store/ })).toBeVisible();
  await page.waitForTimeout(2500);
  expect(await tick(page)).toBe(0);
  await expect(page.getByTestId("store")).toHaveAttribute("data-glide", "skipped");
  await page.getByRole("button", { name: /start the walk/i }).click();
  await expect.poll(() => tick(page)).toBeGreaterThan(0);
});

/** WCAG contrast ratio of two sRGB colors. */
function ratio(a: number[], b: number[]) {
  const lum = (c: number[]) => {
    const [r, g, bl] = c.map((v) => {
      const s = v / 255;
      return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

for (const scheme of ["light", "dark"] as const) {
  test(`panels are readable over any view, ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto("/");
    await expect.poll(() => tick(page)).toBeGreaterThan(0);
    const pairs = await page.locator(".tag").evaluateAll((tags) =>
      tags.flatMap((tag) => {
        const parse = (s: string) => (s.match(/[\d.]+/g) ?? []).map(Number);
        const bg = parse(getComputedStyle(tag).backgroundColor);
        return [...tag.querySelectorAll<HTMLElement>("*")]
          .filter((el) => el.childElementCount === 0 && el.textContent!.trim())
          .map((el) => ({ fg: parse(getComputedStyle(el).color), bg }));
      }),
    );
    expect(pairs.length).toBeGreaterThan(2);
    for (const { fg, bg } of pairs) {
      // A panel's own alpha lets the store show through: test it over white and black.
      for (const behind of [255, 0]) {
        const a = bg[3] ?? 1;
        const seen = bg.slice(0, 3).map((v) => v * a + behind * (1 - a));
        expect(ratio(fg.slice(0, 3), seen)).toBeGreaterThanOrEqual(4.5);
      }
    }
    const axe = await new AxeBuilder({ page }).analyze();
    expect(axe.violations).toEqual([]);
  });
}

test("no 3D support shows a message and a link to the results", async ({ page }) => {
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, kind: string, ...rest: unknown[]) {
      if (kind.startsWith("webgl")) return null;
      return (original as (...a: unknown[]) => unknown).call(this, kind, ...rest);
    } as typeof original;
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { name: /3D view/i })).toBeVisible();
  await expect(page.getByRole("link", { name: "See the results" })).toBeVisible();
});
