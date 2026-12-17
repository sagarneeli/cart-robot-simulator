// Records frame intervals in a busy store on this machine: node e2e/frames.mjs
import { chromium } from "@playwright/test";
const browser = await chromium.launch({ args: ["--use-angle=metal", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
await page.goto(process.env.URL ?? "http://localhost:5180/");
await page.getByRole("combobox", { name: "Crowd" }).selectOption("busy");
await page.waitForTimeout(4000);
const gaps = await page.evaluate(
  () =>
    new Promise((done) => {
      const out = [];
      let last = performance.now();
      const end = last + 15000;
      const f = (t) => {
        out.push(t - last);
        last = t;
        if (t < end) requestAnimationFrame(f);
        else done(out);
      };
      requestAnimationFrame(f);
    }),
);
const sorted = [...gaps].sort((a, b) => a - b);
const pick = (q) => sorted[Math.floor(q * (sorted.length - 1))].toFixed(2);
const people = await page.evaluate(() => document.querySelector("[data-crowd]")?.getAttribute("data-crowd"));
console.log(JSON.stringify({ crowd: people, frames: gaps.length, p50: pick(0.5), p95: pick(0.95), p99: pick(0.99), max: sorted.at(-1).toFixed(2) }));
await browser.close();
