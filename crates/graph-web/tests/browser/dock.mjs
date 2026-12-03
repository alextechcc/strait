// The panels (Dockview): a tab dragged to the bottom edge of the notebook makes a group under
// it, a tab dragged onto another group's tabs joins them, a closed panel opens again from the
// Panels menu, the layout survives a reload, and no drag leaves anything behind (headless
// Chromium, playwright-core; run as tests/browser/cells.mjs is).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1300, height: 900 } });
const page = await ctx.newPage();
page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
const errors = []; page.on("pageerror", e => errors.push(e.message));
await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
await page.selectOption("#panels", "-reset"); await page.waitForTimeout(400);
const groups = () => page.locator("#work .dv-groupview").count();
const tab = t => page.locator("#work .dv-tab", { hasText: t }).first();
const groupOf = async t => tab(t).evaluate(el => [...document.querySelectorAll("#work .dv-groupview")].indexOf(el.closest(".dv-groupview")));
const leftovers = () => page.evaluate(() => document.querySelectorAll(".dv-drop-target-anchor:not([style*='display: none']), .dv-drop-target-overlay, [class*='ghost']").length);
check((await groups()) === 2, `the default layout: the notebook and the side tabs (${await groups()} groups)`);
check(await tab("Application").evaluate(el => el.classList.contains("dv-active-tab")), "Application is the side's tab in front");
// Docs to the bottom edge of the notebook's group
const nb = page.locator("#work .dv-groupview").first();
const box = await nb.boundingBox();
await tab("Docs").dragTo(nb, { targetPosition: { x: box.width / 2, y: box.height - 12 }, force: true });
await page.waitForTimeout(600);
check((await groups()) === 3, `Docs dragged to the bottom makes a group of its own (${await groups()} groups)`);
const nbBox = await page.locator("#work .dv-groupview").nth(await groupOf("Notebook")).boundingBox();
const docsBox = await page.locator("#work .dv-groupview").nth(await groupOf("Docs")).boundingBox();
check(docsBox.y > nbBox.y + 10 && Math.abs(docsBox.x - nbBox.x) < 4, "under the notebook");
check((await leftovers()) === 0, "nothing of the drag is left on the page");
// Graph onto the notebook's tabs
// (onto the empty part of the notebook group's tab bar)
const bar = page.locator("#work .dv-groupview").nth(await groupOf("Notebook")).locator(".dv-void-container");
await tab("Graph").dragTo(bar, { force: true });
await page.waitForTimeout(600);
check((await groupOf("Graph")) === (await groupOf("Notebook")), "Graph dragged onto the notebook's tabs joins them");
check((await leftovers()) === 0, "nothing of that drag is left either");
// close the Assistant and open it again
await tab("Assistant").click(); await page.waitForTimeout(200);
await tab("Assistant").locator(".dv-default-tab-action").click().catch(async () => { await tab("Assistant").hover(); await tab("Assistant").locator(".dv-default-tab-action").click(); });
await page.waitForTimeout(300);
check((await page.locator("#work .dv-tab", { hasText: "Assistant" }).count()) === 0, "the Assistant is closed");
await page.selectOption("#panels", "assistant"); await page.waitForTimeout(400);
check((await page.locator("#work .dv-tab", { hasText: "Assistant" }).count()) === 1 && await page.locator("#asstform").isVisible(), "and open again, with its form");
// the layout is kept
const before = await groups(), docsGroup = await groupOf("Docs");
await page.waitForTimeout(400);
await page.reload(); await page.waitForSelector(".cell .cm-content", { state:"attached" }); await page.waitForTimeout(800);
await tab("Notebook").click(); await page.waitForTimeout(200);
check((await groups()) === before && (await groupOf("Graph")) === (await groupOf("Notebook")), `the layout is kept over a reload (${await groups()} groups)`);
check(await page.locator(".cell .cm-content").first().isVisible(), "the notebook still works");
// a layout that cannot be read gives the default
await page.evaluate(() => localStorage.setItem("graph.dockview.v2", JSON.stringify({ grid: "broken" })));
await page.reload(); await page.waitForSelector(".cell .cm-content", { state:"attached" }); await page.waitForTimeout(800);
check((await groups()) === 2, "a broken saved layout gives the default one");
await page.selectOption("#panels", "-reset"); await page.waitForTimeout(300);
check(errors.length === 0, `no errors ${JSON.stringify(errors)}`);
// a phone: the panes are tabs of one group, and are not dragged
const phone = await browser.newContext({ viewport: { width: 390, height: 844 } });
const pp = await phone.newPage();
pp.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
await pp.goto(base + "/"); await pp.waitForSelector(".cell .cm-content");
check((await pp.locator("#work .dv-groupview").count()) === 1, "a phone has one group of tabs");
await pp.locator("#work .dv-tab", { hasText: "Graph" }).first().click(); await pp.waitForTimeout(300);
check(await pp.locator("#viz").isVisible(), "a tab shows its pane");
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
