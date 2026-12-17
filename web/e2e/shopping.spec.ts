import { expect, test, type Page } from "@playwright/test";

const panel = (page: Page) => page.getByRole("region", { name: "Shopping list" });

/** Opens the store; on phones the list starts folded, so open it as a visitor would. */
async function visit(page: Page) {
  await page.goto("/");
  const show = panel(page).getByRole("button", { name: "Show the shopping list" });
  if (await show.isVisible()) await show.click();
}

async function ask(page: Page, text: string) {
  const box = panel(page).getByRole("textbox", { name: "Ask for a recipe" });
  await box.fill(text);
  await box.press("Enter");
}

test.beforeEach(async ({ page }) => {
  // The assistant server is not running in these tests; nothing should need it for recipes.
  await page.route("**/v1/assistant", (r) => r.abort());
});

test("approve and undo a list", async ({ page }) => {
  await visit(page);
  await ask(page, "What do I need for a vegetable curry?");
  const p = panel(page);
  await expect(p.getByRole("listitem")).toHaveCount(10);
  await expect(page.getByTestId("store")).toHaveAttribute("data-marks", "0");
  await p.getByRole("button", { name: "Use this list" }).click();
  await expect(p.getByRole("checkbox")).toHaveCount(10);
  await expect(page.getByTestId("store")).toHaveAttribute("data-marks", "10");
  await p.getByRole("button", { name: "Undo" }).click();
  await expect(p.getByRole("checkbox")).toHaveCount(0);
  await expect(page.getByTestId("store")).toHaveAttribute("data-marks", "0");
});

test("tick an item by hand", async ({ page }) => {
  await visit(page);
  await ask(page, "pancakes");
  await panel(page).getByRole("button", { name: "Use this list" }).click();
  const box = panel(page).getByRole("checkbox", { name: /Eggs/ });
  await box.check();
  await expect(box).toBeChecked();
  await expect(panel(page)).toContainText(/1 of \d+ in the cart/);
});

test("pick an item within 1.5 m", async ({ page }, info) => {
  test.skip(info.project.name !== "desktop", "walks with the keyboard");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await visit(page);
  await ask(page, "I need plain flour");
  await panel(page).getByRole("button", { name: "Use this list" }).click();
  const pick = page.getByRole("button", { name: "Pick Plain flour" });
  await expect(pick).toHaveCount(0);
  await page.keyboard.press("2");
  await page.keyboard.down("ArrowDown");
  await expect.poll(async () => Number((await page.getByTestId("store").getAttribute("data-shopper"))?.split(",")[1]), { timeout: 20_000 }).toBeGreaterThan(4.3);
  await page.keyboard.up("ArrowDown");
  await expect(pick).toBeVisible();
  await page.keyboard.press("e");
  await expect(panel(page).getByRole("checkbox", { name: /Plain flour/ })).toBeChecked();
});

test("recipes work while the server is asleep, and other questions say so", async ({ page }) => {
  await visit(page);
  await ask(page, "a picnic in the park");
  await expect(panel(page)).toContainText(/asleep|offline/i);
  await ask(page, "bolognese");
  await expect(panel(page).getByRole("listitem").first()).toBeVisible();
});

test("a reply cut off mid-way says so, and the list keeps working", async ({ page }) => {
  await page.route("**/v1/assistant", (r) =>
    r.fulfill({ contentType: "application/x-ndjson", body: '{"type": "step", "text": "Asking a free AI model"}\n{"type": "item", "id": "ap' }),
  );
  await visit(page);
  await ask(page, "a picnic in the park");
  await expect(panel(page)).toContainText(/connection dropped/i);
  await ask(page, "bolognese");
  await expect(panel(page).getByRole("listitem").first()).toBeVisible();
});

test("a slow server says it is waking up", async ({ page }) => {
  await page.route("**/v1/assistant", async (r) => {
    await new Promise((done) => setTimeout(done, 6000));
    await r.fulfill({ contentType: "application/x-ndjson", body: '{"type": "done", "source": "ai", "missing": []}\n' });
  });
  await visit(page);
  await ask(page, "a picnic in the park");
  await expect(panel(page)).toContainText(/waking/i, { timeout: 5000 });
});

test("the voice notice comes before the microphone is used", async ({ page }) => {
  await page.addInitScript(() => {
    class Fake {
      onresult: unknown = null;
      onend: unknown = null;
      onerror: unknown = null;
      lang = "";
      start() {
        (window as unknown as { started: number }).started = ((window as unknown as { started?: number }).started ?? 0) + 1;
      }
      stop() {}
    }
    Object.assign(window, { SpeechRecognition: Fake, webkitSpeechRecognition: Fake });
  });
  await visit(page);
  await panel(page).getByRole("button", { name: "Speak" }).click();
  await expect(panel(page)).toContainText(/sends speech to/i);
  expect(await page.evaluate(() => (window as unknown as { started?: number }).started ?? 0)).toBe(0);
  await panel(page).getByRole("button", { name: "Use the microphone" }).click();
  expect(await page.evaluate(() => (window as unknown as { started?: number }).started ?? 0)).toBe(1);
});

test("browsers without speech recognition show no microphone", async ({ page }) => {
  await page.addInitScript(() => {
    for (const k of ["SpeechRecognition", "webkitSpeechRecognition"]) Object.defineProperty(window, k, { value: undefined });
  });
  await visit(page);
  await expect(panel(page).getByRole("textbox", { name: "Ask for a recipe" })).toBeVisible();
  await expect(panel(page).getByRole("button", { name: "Speak" })).toHaveCount(0);
});
