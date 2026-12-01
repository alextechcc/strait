// The language's own tools in the page (headless Chromium, playwright-core): what is wrong
// with a name marked under it after a run (`/api/diagnostics`), its fix in the right-click
// menu, completion from `tool_completion` (`/api/complete_at`), and the Docs pane's cell page
// listing the names the tools read in the cell (`/api/symbols`). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/tooling.mjs http://127.0.0.1:8799
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1300, height: 900 } });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", e => errors.push(e.message));
page.on("dialog", d => d.accept());
await page.goto(base + "/");
await page.waitForSelector(".cell .cm-content");
await page.click("#reset").catch(() => {});
await page.waitForTimeout(700);
const texts = ["total: 3;", "twice: totl * 2;"];
for (let k = 0; k < texts.length; k++) {
  if (k > 0) { await page.click("#addcell"); await page.waitForTimeout(250); }
  await page.locator(".cell .cm-content").nth(k).fill(texts[k]);
}
// the run, then the tools' marks
await page.waitForSelector(".diag", { timeout: 30000 }).catch(() => {});
const marks = await page.locator(".diag").count();
check(marks === 1, `one name marked (${marks})`);
const title = await page.locator(".diag").first().getAttribute("title").catch(() => "");
check(/nothing called `totl`/.test(title || "") && /total/.test(title || ""), `the mark says what is wrong and its help: ${title}`);
// right click on `totl`: the fix first
const at = await page.evaluate(() => {
  const pre = document.querySelectorAll(".cell .ed .cm-content")[1];
  const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n;
  while ((n = w.nextNode())) {
    const i = n.data.indexOf("totl"); if (i < 0) continue;
    const rg = document.createRange(); rg.setStart(n, i + 1); rg.setEnd(n, i + 2);
    const q = rg.getBoundingClientRect(); return { x: q.left + q.width / 2, y: q.top + q.height / 2 };
  }
  return null;
});
check(!!at, "found totl");
if (at) {
  await page.mouse.click(at.x, at.y, { button: "right" });
  await page.waitForFunction(() => [...document.querySelectorAll("#ctxmenu button")].some(b => /Fix:/.test(b.textContent)), null, { timeout: 15000 }).catch(() => {});
  const items = await page.locator("#ctxmenu button").allTextContents();
  check(items.some(t => /Fix: write `total`/.test(t)), `the menu offers the fix: ${items.join(" | ")}`);
  const fix = page.locator("#ctxmenu button", { hasText: "Fix:" }).first();
  if (await fix.count()) {
    await fix.click();
    await page.waitForTimeout(300);
    const code = await page.evaluate(() => document.querySelectorAll(".cell .cm-editor")[1].value);
    check(code === "twice: total * 2;", `the fix is written: ${code}`);
    await page.waitForFunction(() => document.querySelectorAll(".diag").length === 0, null, { timeout: 20000 }).catch(() => {});
    check((await page.locator(".diag").count()) === 0, "no mark once it is fixed");
  }
}
// completion: `tw` offers `twice`
await page.click("#addcell"); await page.waitForTimeout(250);
const third = page.locator(".cell .cm-content").nth(2);
await third.click();
await page.keyboard.type("x: tw");
await page.waitForFunction(() => [...document.querySelectorAll("#chips button")].some(b => b.textContent === "twice"), null, { timeout: 15000 }).catch(() => {});
const chips = await page.locator("#chips button").allTextContents();
check(chips.includes("twice"), `completion offers twice: ${chips.join(", ")}`);
// the Docs pane's cell page: the names the tools read in the cell
await page.selectOption("#panels", "docs").catch(() => {});
await page.waitForTimeout(500);
await page.locator(".cell .cm-content").nth(0).click();
await page.waitForTimeout(2500);
const docs = await page.locator("#docsbody").textContent().catch(() => "");
check(/Cell\s*1/.test(docs || "") && /total/.test(docs || ""), "the Docs pane shows cell 1 and its name");
check(errors.length === 0, `nothing throws ${errors.join("; ")}`);
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
