// The seven "Events" examples (`examples/events/`), each opened from the Examples menu and its
// page clicked in its frame, the Application tab's (headless Chromium, playwright-core). Run a local
// server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/event_examples.mjs http://127.0.0.1:8799
//
// For each: the page is shown, its buttons look like buttons, a click (or a form sent) changes
// what the page says as the notebook's prose promises, every button of the page is answered,
// the Application tab's Events pane lists each settle newest first by kind, and nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

// each example: its id, a selector its page has, and what to do and see
const EXAMPLES = [
  ["ev-inputs", "button", async (f, see) => {
    await f.locator("button", { hasText: "apples" }).first().click();
    await see("apples: 1", "a click goes into the input of the counter clicked");
    await f.locator("button", { hasText: "say hello" }).click();
    await see("hello", "a Notice sent to the topic is read by the log");
  }],
  ["ev-on", "h2", async (f, see) => {
    await f.locator("button", { hasText: "+1 point" }).click();
    await see("1 points", "the bonus sends the score one Point");
    await see("ring (1 dings)", "and the echo, stepping over the bonus's events, the bell a Ding");
    await f.locator("button", { hasText: "ring" }).click();
    await see("ring (2 dings)", "a press of the bell sends the bell one Ding");
    await f.locator("button", { hasText: "ring" }).click();
    await see("ring (3 dings)", "each press one Ding, and a Ding sends nothing");
  }],
  ["ev-series", "button", async (f, see) => {
    await f.locator("button", { hasText: "push" }).first().click();
    await see("is Open", "a push opens the front door, and its move is listed");
  }],
  ["ev-watching", "button", async (f, see) => {
    for (let i = 0; i < 3; i++) await f.locator("button", { hasText: "warmer" }).click();
    await see("too hot 1 times", "When sends once the room passes 22°");
    await see("22 to 23", "the watch sends each change");
  }],
  ["ev-outside", "form", async (f, see) => {
    await f.locator("input[name=path]").fill("html.graph");
    await f.locator("input[name=path]").press("Enter");
    await see("html.graph has", "a Read is answered with the file");
    await f.locator("button", { hasText: "push" }).click();
    await see("open for 1 s", "the clock ticks while the door is open");
    await f.locator("button", { hasText: "push" }).click();
  }],
  ["ev-rows", "form", async (f, see) => {
    await f.locator("input[placeholder=name]").fill("Ann");
    await see("Ann <", "what is typed goes into its own box's input");
    await f.locator("input[name=title]").fill("milk");
    await f.locator("input[name=title]").press("Enter");
    await see("1 left", "a todo added");
    await f.locator("li input[type=checkbox]").first().click();
    await see("0 left", "ticked by its own box");
  }],
  ["ev-thermostat", "button", async (f, see) => {
    await f.locator("button", { hasText: "want 22" }).click();
    await see("wanted 22", "SetTarget changes the target");
    await f.locator("button", { hasText: "reads 31" }).click();
    await see("at 31", "a reading over the limit is an alarm, listed");
  }],
];

for (const [id, has, act] of EXAMPLES) {
  const ctx = await browser.newContext({ viewport: { width: 1300, height: 900 } });
  const page = await ctx.newPage();
  page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
  const errors = [], answers = [];
  page.on("pageerror", e => errors.push(e.message));
  // (an event nothing on the page takes, a focus leaving a button, is dropped: no answer)
  page.on("response", async r => { if (r.url().includes("/api/page_event")) { try { const a = await r.json(); if (!a.dropped) answers.push(a); } catch (e) {} } });
  await page.goto(base + "/");
  await page.waitForSelector(".cell .cm-content");
  await page.selectOption("#examples", id);
  // the page's frame: the one that shows a BrowserPage (its elements that take events are
  // written with their addresses, `data-at`; a cell that only shows an element, such as
  // `one_counter`, has none)
  let frame = null;
  for (let i = 0; i < 240 && !frame; i++) {
    for (const f of page.frames()) {
      if (f !== page.mainFrame() && await f.$(has).catch(() => null) && await f.$("[data-at]").catch(() => null)) { frame = f; break; }
    }
    if (!frame) await page.waitForTimeout(500);
  }
  check(!!frame, `${id}: the page is shown (in the Application tab, or a cell)`);
  if (!frame) { await ctx.close(); continue; }
  await (await frame.frameElement()).scrollIntoViewIfNeeded();
  const see = async (text, what) => {
    let ok = false;
    for (let t = 0; t < 300 && !ok; t++) {
      ok = await frame.evaluate(s => document.body.innerText.includes(s), text).catch(() => false);
      if (!ok) await page.waitForTimeout(100);
    }
    check(ok, `${id}: ${what} (${JSON.stringify(text)})`);
  };
  check(await frame.evaluate(() => [...document.querySelectorAll("button:not([class])")].every(b => parseFloat(getComputedStyle(b).borderTopWidth) > 0 && parseFloat(getComputedStyle(b).paddingLeft) >= 6)), `${id}: the page's buttons look like buttons`);
  await act(frame, see);
  // every button of the page answers when clicked (none is dropped silently)
  const silent = [];
  for (const b of await frame.$$("button")) {
    if (!(await b.isVisible().catch(() => false))) continue;
    const name = (await b.innerText().catch(() => "?")).trim(), n = answers.length;
    await b.click().catch(() => {});
    let ok = false;
    for (let t = 0; t < 100 && !ok; t++) { ok = answers.length > n; if (!ok) await page.waitForTimeout(100); }
    if (!ok || answers.slice(n).some(a => a.error)) silent.push(name + (ok ? ": " + answers.slice(n).find(a => a.error).error : ": no answer"));
  }
  check(!silent.length, `${id}: every button of the page is answered ${silent.length ? JSON.stringify(silent) : ""}`);
  // the Application tab's Events pane: a row a settle, newest first, by kind (never by the
  // element's place in the page)
  const rows = page.locator("#evlog .ev-row");
  check(await rows.count() > 0 && await rows.first().getAttribute("data-k") === String(await rows.count() - 1), `${id}: the Events pane lists each settle, newest first (${await rows.count()})`);
  check(await rows.first().locator(".ev-sent .ev-k").count() === 1 && !/page\.view/.test(await page.locator("#evlog").innerText()), `${id}: each event by its kind, not by its place in the page (${(await rows.first().innerText().catch(() => "")).slice(0, 120)})`);
  check(errors.length === 0, `${id}: nothing throws ${errors.length ? JSON.stringify(errors) : ""}`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
