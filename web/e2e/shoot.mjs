// Development helper: screenshots of the store at the given size and theme.
import { chromium } from "@playwright/test";
const [,, out, w = "1440", h = "900", scheme = "light", wait = "4500", touch = "0"] = process.argv;
const gpu = ["--use-angle=metal", "--ignore-gpu-blocklist"];
const browser = await chromium.launch({ args: gpu });
const page = await browser.newPage({ viewport: { width: +w, height: +h }, colorScheme: scheme, hasTouch: touch === "1", isMobile: touch === "1", deviceScaleFactor: 2 });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
await page.goto(process.env.URL ?? "http://localhost:5180/");
await page.waitForTimeout(+wait);
await page.screenshot({ path: out });
console.log(JSON.stringify({ errors, tick: await page.getByTestId("store").getAttribute("data-tick").catch(() => null) }));
await browser.close();
