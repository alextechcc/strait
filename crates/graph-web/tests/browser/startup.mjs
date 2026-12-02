// The page starts whichever pane is in front, on a desktop and on a phone, with no error:
// each pane's parts are found and wired even when its tab is behind another, and the
// Assistant, the Docs and the Rust work once their tab is opened (headless Chromium,
// playwright-core; run as tests/browser/cells.mjs is).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const PANES = ["notebook", "rusttypes", "rustimpls", "graph", "docs", "assistant"];
for (const [label, viewport] of [["desktop", { width: 1300, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  for (const front of PANES) {
    const ctx = await browser.newContext({ viewport });
    const page = await ctx.newPage();
    page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
    const errors = []; page.on("pageerror", e => errors.push(e.message));
    // first visit: the default layout; then the pane `front` put in front, and the page loaded again
    await page.goto(base + "/"); await page.waitForSelector("#work .dv-tab");
    await page.locator("#work .dv-tab", { hasText: { notebook:"Notebook", rusttypes:"Rust: Types", rustimpls:"Rust: Impls", graph:"Graph", docs:"Docs", assistant:"Assistant" }[front] }).first().click();
    await page.waitForTimeout(700);
    await page.reload(); await page.waitForSelector("#work .dv-tab"); await page.waitForTimeout(1500);
    const ready = await page.evaluate(() => !!window.graphAssistant && typeof window.graphViz === "object");
    check(errors.length === 0 && ready, `${label}, ${front} in front: starts with no error ${errors.length ? JSON.stringify(errors) : ""}`);
    // every pane opened in turn works
    for (const t of ["Docs", "Assistant", "Rust: Types", "Graph", "Notebook"]) {
      await page.locator("#work .dv-tab", { hasText: t }).first().click(); await page.waitForTimeout(400);
    }
    check(errors.length === 0 && await page.locator(".cell .cm-content").first().isVisible(), `${label}, ${front} in front: every pane opens`);
    await ctx.close();
  }
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
