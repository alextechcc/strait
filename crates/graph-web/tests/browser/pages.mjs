// A rendered page changes the program's inputs with its own controls, in a cell and in the
// Application tab (headless Chromium, playwright-core). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/pages.mjs http://127.0.0.1:8799
//
// It checks that
// - the plain page (`plain-page`): typing a name into the page's own form in the cell gives
//   the input `name` (its control at its cell, its row in the Application tab) and the
//   outputs follow (the page in the cell and in the tab, the export's `title`); a count typed
//   into the page in the tab does the same for `count`;
// - its export's inputs are `name` and `count`, nothing more: no `page.name`, `page_name`
//   or `page_count` anywhere, and the runner takes nothing besides the program's inputs;
// - TodoMVC: a todo added in the cell's page, and one added in the tab's page;
// - the Rust section holds no input control and no output value; nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

async function open() {
  const ctx = await browser.newContext({ viewport: { width: 1600, height: 1000 } });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  const until = async (f, ms = 60000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(150); } return false; };
  return { ctx, page, errors, until };
}
// the Rust section: no control of an input, no value of an output
const rustHoldsNoValues = page => page.evaluate(() => {
  const d = document.getElementById("rprust");
  return !!d && !d.querySelector(".row.inp, .inslot, .inbox, input.v, select.v, .ap-out, .ap-val, .rn-out, .rn-value, .rn-state");
});

// ---- the plain page
{
  const { ctx, page, errors, until } = await open();
  await page.selectOption("#examples", "plain-page");
  const cellFrame = () => page.frameLocator("#cells .cell iframe.page").first();
  const tabFrame = () => page.frameLocator('#apexports .ap-out[data-o="html"] iframe.page');
  const cellRow = p => page.locator(`#cells .row.inp[data-p="${p}"]`);
  const tabRow = p => page.locator(`#apexports .row.inp[data-p="${p}"]`);
  const title = () => page.locator('#apexports .ap-out[data-o="title"] .ap-val').innerText().catch(() => "");
  check(await until(async () => await cellFrame().locator("input[name=name]").count() === 1 && await tabFrame().locator("input[name=name]").count() === 1, 240000), "plain page: the page is shown in its cell and in the tab");
  check(await until(async () => JSON.stringify(await page.locator("#apexports .ap-in").evaluateAll(rs => rs.map(r => r.dataset.p))) === '["name","count"]'), `plain page: its export's inputs are name and count (${await page.locator("#apexports .ap-in").evaluateAll(rs => rs.map(r => r.dataset.p))})`);
  const all = await page.locator("#apbody .row.inp, #cells .row.inp").evaluateAll(rs => rs.map(r => r.dataset.p));
  check(all.every(p => !/^page[._]/.test(p)) && (await page.locator("#aprunner").isHidden()), `plain page: no page.name, page_name or page_count anywhere, and the runner takes nothing more (${all})`);

  // typed into the page in the cell
  const name = cellFrame().locator("input[name=name]");
  await name.fill("Zed");
  check(await until(async () => await cellRow("name").locator("input.vtext").inputValue() === "Zed"), "plain page: a name typed into the cell's page gives the input name (its control at its cell)");
  check(await until(async () => await tabRow("name").locator("input.vtext").inputValue() === "Zed"), "plain page: and its row in the Application tab");
  check(await until(async () => /Hello, Zed!/.test(await cellFrame().locator("h1").innerText())), "plain page: the cell's page follows");
  check(await until(async () => /Hello, Zed!/.test(await tabFrame().locator("h1").innerText())), "plain page: the tab's page follows");
  check(await until(async () => /Hello, Zed!/.test(await title())), `plain page: the export's title follows (${await title()})`);

  // typed into the page in the tab
  const count = tabFrame().locator("input[name=count]");
  await count.fill("4");
  check(await until(async () => await cellRow("count").locator("input.vnum").inputValue() === "4"), "plain page: a count typed into the tab's page gives the input count (its control at its cell)");
  check(await until(async () => await tabRow("count").locator("input.vnum").inputValue() === "4"), "plain page: and its row in the tab");
  check(await until(async () => (await tabFrame().locator("#twice").innerText()) === "8" && (await cellFrame().locator("#twice").innerText()) === "8"), "plain page: what follows from it is worked out again, in both pages");
  check(await until(async () => await cellFrame().locator("input[name=count]").inputValue() === "4"), "plain page: the cell's page shows the count given in the tab");
  // a value outside the input's set, typed into the page, is not taken
  await count.fill("-3");
  await page.waitForTimeout(1500);
  check(await cellRow("count").locator("input.vnum").inputValue() === "4", "plain page: a count outside its set typed into the page is not taken");
  check(await rustHoldsNoValues(page), "plain page: the Rust section holds no input control and no output value");
  check(await page.locator("#apexports .ap-rustgave").count() === 0, `plain page: the Rust and the notebook agree (no difference shown) ${await page.locator("#apexports .ap-out:has(.ap-rustgave)").evaluateAll(rs => rs.map(r => r.dataset.o + ": " + r.querySelector(".ap-rustgave").textContent + " / " + r.querySelector(".ap-val").textContent.slice(0, 80)))}`);
  check(errors.length === 0, `plain page: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}

// ---- TodoMVC: clicked in the cell and in the tab
{
  const { ctx, page, errors, until } = await open();
  await page.selectOption("#examples", "todomvc");
  const cellFrame = () => page.locator("#cells .cell:has(iframe.page)").last().frameLocator("iframe.page");
  const tabFrame = () => page.frameLocator('#apexports .ap-out[data-o="page"] iframe.page');
  check(await until(async () => await cellFrame().locator("#todoapp").count() === 1 && await tabFrame().locator("#todoapp").count() === 1, 240000), "todomvc: the page is shown in its cell and in the tab");
  const add = async (frame, words) => { const box = frame().locator("form input:not([type=checkbox])").first(); await box.fill(words); await box.press("Enter"); };
  await add(cellFrame, "Milk");
  check(await until(async () => /Milk/.test(await cellFrame().locator("#todo-list").innerText())), "todomvc: a todo added in the cell's page");
  await add(tabFrame, "Bread");
  check(await until(async () => /Bread/.test(await tabFrame().locator("#todo-list").innerText())), "todomvc: a todo added in the tab's page");
  await tabFrame().locator("#todo-list li input[type=checkbox]").first().click();
  check(await until(async () => await tabFrame().locator("#todo-list li.tm-done").count() === 1), "todomvc: a todo ticked in the tab's page");
  check(await rustHoldsNoValues(page), "todomvc: the Rust section holds no input control and no output value");
  check(errors.length === 0, `todomvc: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}

await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
