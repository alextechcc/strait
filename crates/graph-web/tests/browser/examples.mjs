// Every example of the Examples menu loads, and runs in Runtime, without an error on the
// page (headless Chromium, playwright-core). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/examples.mjs http://127.0.0.1:8799
//
// For each example: the cells and tabs load; with Runtime off and on, no exception reaches
// the page, every cell is drawn, and in Runtime the cells that define inputs have an Inputs
// box (on top of the cell) with an editor for each.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1300, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  let errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
  const ids = await page.evaluate(async () => (await (await fetch("/api/examples")).json()).examples.map(e => e.id));
  for (const id of ids) {
    errors = [];
    if (await page.locator("#runtime").getAttribute("aria-pressed") === "true") { await page.click("#runtime"); await page.waitForTimeout(300); }
    await page.selectOption("#examples", id);
    await page.waitForFunction(() => !document.querySelector("#busy") || document.querySelector("#busy").hidden, null, { timeout: 30000 }).catch(() => {});
    await page.waitForTimeout(2500);
    const cells = await page.locator(".cell").count();
    check(cells > 0 && errors.length === 0, `${label} ${id}: loads (${cells} cells) ${errors.length ? JSON.stringify(errors) : ""}`);
    errors = [];
    await page.click("#runtime");
    await page.waitForTimeout(3500);
    const boxes = await page.locator(".pv:not([hidden]) .row.inp").count(), editors = await page.locator(".pv:not([hidden]) .inslot .inbox").count();
    check(errors.length === 0 && boxes === editors, `${label} ${id}: runs in Runtime (${boxes} inputs, ${editors} editors) ${errors.length ? JSON.stringify(errors) : ""}`);
    if (id === "inputs" || id === "page") check(boxes > 0, `${label} ${id}: has an Inputs box`);
    if (process.env.SHOTS && id === "page") await page.screenshot({ path: `${process.env.SHOTS}/example-${id}-${label}.png` });
    await page.click("#runtime"); await page.waitForTimeout(300);
  }
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
