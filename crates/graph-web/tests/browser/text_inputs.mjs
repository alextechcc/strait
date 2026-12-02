// A scripted browser check of a text's input box (headless Chromium, playwright-core). Run a
// local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/text_inputs.mjs http://127.0.0.1:8799
//
// It checks, at desktop and phone width, that a `Str` input's box (and a list of texts'
// rows) is a textarea: one line tall at first, Enter a new line of the text (not the next
// row), taller with each line, resizable, 16px on a phone, and the text taken as typed.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1280, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport, hasTouch: label === "phone" });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  const until = async (f, ms = 30000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(150); } return false; };
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  await page.click("#reset"); await page.waitForTimeout(600);
  await page.locator(".cell .cm-content").first().fill('name: Str;\nwords: [Str; _];\nn: name.len;\nlines: (split: { text: name, by: "\\n" }).parts.len;\ncount: words.len');
  const row = p => page.locator(`#cells .row.inp[data-p="${p}"]`);
  check(await until(async () => await row("name").locator("textarea.vtext").count() === 1), `${label}: a text's box is a textarea`);
  const box = row("name").locator("textarea.vtext");
  const h1 = await box.evaluate(t => t.getBoundingClientRect().height);
  check(await box.evaluate(t => t.rows === 1 && getComputedStyle(t).resize !== "none"), `${label}: one line tall at first, resizable`);
  if (label === "phone") check(await box.evaluate(t => getComputedStyle(t).fontSize) === "16px", `${label}: 16px, so a phone does not zoom`);
  await box.click(); await box.fill("");
  await page.keyboard.type("a"); await page.keyboard.press("Enter"); await page.keyboard.type("b");
  check(await box.inputValue() === "a\nb", `${label}: Enter is a new line of the text (${JSON.stringify(await box.inputValue())})`);
  check(await box.evaluate((t, h) => t.rows === 2 && t.getBoundingClientRect().height > h, h1), `${label}: and the box grows with it`);
  check(await until(async () => await page.evaluate(async () => {
    const r = await (await fetch("/api/tree?given=" + encodeURIComponent(JSON.stringify([["name", "a\nb", "Str"]])))).json();
    return JSON.stringify(r.inputs?.name?.given);
  }) === JSON.stringify("\"a\\nb\"")), `${label}: given as typed, the new line in it`);
  // a list of texts: Enter in a row is a new line of that member, not the next row
  const add = row("words").locator(".vrow.vnew textarea.vtext").first();
  check(await until(async () => await add.count() === 1), `${label}: a list of texts' new row is a textarea`);
  await add.click(); await page.keyboard.type("x"); await page.keyboard.press("Enter"); await page.keyboard.type("y");
  await page.waitForTimeout(500);
  const members = await row("words").locator(".vrow:not(.vnew) textarea.vtext").evaluateAll(ts => ts.map(t => t.value));
  check(members.length === 1 && members[0] === "x\ny", `${label}: Enter in a row is a new line of the member (${JSON.stringify(members)})`);
  check((await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)) <= 0, `${label}: nothing wider than the page`);
  check(!errors.length, `${label}: no errors on the page (${errors.slice(0, 3).join(" | ")})`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
