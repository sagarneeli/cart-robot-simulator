// Bytes a visitor downloads to open the store, before any optional model.
// node bench/size.mjs http://localhost:3000
import { createRequire } from "node:module";

const { chromium } = createRequire(new URL("../web/package.json", import.meta.url))("@playwright/test");
const url = process.argv[2] ?? "http://localhost:3000";
const LIMIT = 3_000_000;

const browser = await chromium.launch();
const page = await browser.newPage();
await page.goto(url, { waitUntil: "networkidle" });
await page.getByTestId("store").waitFor();
await page.waitForTimeout(2000);
const files = await page.evaluate(() =>
  [...performance.getEntriesByType("navigation"), ...performance.getEntriesByType("resource")].map((e) => [e.name, e.transferSize]),
);
await browser.close();

const total = files.reduce((sum, [, size]) => sum + size, 0);
for (const [name, size] of files.sort((a, b) => b[1] - a[1]).slice(0, 6)) console.log(`${(size / 1000).toFixed(0).padStart(6)} kB  ${new URL(name).pathname}`);
console.log(`first download: ${(total / 1e6).toFixed(2)} MB in ${files.length} files, limit ${LIMIT / 1e6} MB`);
process.exitCode = total < LIMIT ? 0 : 1;
