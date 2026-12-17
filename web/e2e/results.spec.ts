import { expect, test } from "@playwright/test";
import { readFileSync } from "node:fs";

interface Range { mean: number; low: number; high: number }
interface Summary { group: string; near: Range; lost: Range; wrong_person_seconds: Range; contacts: Range; safety_stops: Range }
interface Run { driver: string; summary: Summary[]; walks: { seed: number; crowd: string; hard: boolean; lost: boolean }[] }
const results: { drivers: Run[] } = JSON.parse(readFileSync(new URL("../../walks/results.json", import.meta.url), "utf8"));
const NAMES: Record<string, string> = { astar: "A*", dijkstra: "Dijkstra", bug2: "Bug2" };
const all = (r: Run) => r.summary.find((s) => s.group === "all")!;
const pct = (v: number) => (v * 100).toFixed(1);

test("numbers match walks/results.json", async ({ page }) => {
  await page.goto("/#/results");
  const table = page.getByRole("table", { name: /every measure/i });
  for (const run of results.drivers) {
    const s = all(run);
    const row = table.getByRole("row", { name: new RegExp("^" + NAMES[run.driver].replace("*", "\\*") + " ") });
    await expect(row).toContainText(`${pct(s.near.mean)}% (${pct(s.near.low)}–${pct(s.near.high)})`);
    await expect(row).toContainText(`${pct(s.lost.mean)}% (${pct(s.lost.low)}–${pct(s.lost.high)})`);
    await expect(row).toContainText(s.wrong_person_seconds.mean.toFixed(2));
    await expect(row).toContainText(s.contacts.mean.toFixed(2));
    await expect(row).toContainText(s.safety_stops.mean.toFixed(1));
  }
});

test("says who won and who lost", async ({ page }) => {
  await page.goto("/#/results");
  const byNear = [...results.drivers].sort((a, b) => all(b).near.mean - all(a).near.mean);
  const lead = page.getByTestId("verdict");
  await expect(lead).toContainText(NAMES[byNear[0].driver]);
  await expect(lead).toContainText(NAMES[byNear.at(-1)!.driver]);
  await expect(lead).toContainText(pct(all(byNear[0]).near.mean));
});

test("replays show the recorded movements", async ({ page }) => {
  await page.goto("/#/results");
  const bug2 = results.drivers.find((r) => r.driver === "bug2")!;
  const failed = bug2.walks.find((w) => w.lost)!;
  await page.getByRole("link", { name: new RegExp(`Bug2.*store ${failed.seed}`) }).click();
  const store = page.getByTestId("store");
  await expect(store).toHaveAttribute("data-seed", String(failed.seed));
  await expect(store).toHaveAttribute("data-crowd", failed.crowd);
  await expect(store).toHaveAttribute("data-hard", String(failed.hard));
  await expect(page.getByRole("combobox", { name: "Driver" })).toHaveValue("bug2");
  // The learned driver's failures join once it is trained; until then the page says so.
  await page.goto("/#/results");
  await expect(page.getByText(/learned driver is still training/i)).toBeVisible();
});

test("charts have tables and the page fits 320 pixels", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto("/#/results");
  const charts = page.getByRole("figure");
  await expect(charts).toHaveCount(5);
  await expect(page.getByRole("table", { name: /every measure/i })).toBeAttached();
  const main = page.getByRole("main");
  const [scroll, client] = await main.evaluate((m) => [m.scrollWidth, m.clientWidth]);
  expect(scroll).toBeLessThanOrEqual(client);
});
