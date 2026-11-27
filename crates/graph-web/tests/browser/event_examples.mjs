// The six "Events" examples (`examples/events/`), each opened from the Examples menu and its
// page clicked in the last cell's frame (headless Chromium, playwright-core). Run a local
// server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/event_examples.mjs http://127.0.0.1:8799
//
// For each: the page is shown, a click (or a form sent) changes what the page says as the
// notebook's prose promises, and nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

// each example: its id, a selector its page has, and what to do and see
const EXAMPLES = [
  ["ev-receivers", "button", async (f, see) => {
    await f.locator("button", { hasText: "apples" }).click();
    await see("apples: 1", "a click goes to the counter clicked");
    await f.locator("button", { hasText: "one of each" }).click();
    await see("pears: 1", "a click sent to the channel reaches both counters");
    await see("apples: 2", "the apples too");
  }],
  ["ev-senders", "h2", async (f, see) => {
    await f.locator("button", { hasText: "+1 point" }).click();
    await see("1 points", "the bonus sends the score one Point");
    await f.locator("button", { hasText: "ring" }).click();
    await see("ring (2 dings)", "the bell sends itself two Dings");
  }],
  ["ev-machines", "button", async (f, see) => {
    await f.locator("button", { hasText: "want 22" }).click();
    await see("wanted 22°", "SetTarget changes the target");
    await f.locator("button", { hasText: "reads 23" }).click();
    await see("off", "a warm room turns the heating off");
    await see("3 steps so far", "Init and two steps");
  }],
  ["ev-watching", "button", async (f, see) => {
    for (let i = 0; i < 3; i++) await f.locator("button", { hasText: "warmer" }).click();
    await see("too hot 1 times", "When sends once the room passes 22°");
    await see("was 22, now 23", "the watch sends each change");
  }],
  ["ev-outside", "form", async (f, see) => {
    await f.locator("input[name=path]").fill("html.graph");
    await f.locator("input[name=path]").press("Enter");
    await see("html.graph has", "a Read is answered with the file");
    await f.locator("button", { hasText: "open" }).click();
    await see("open for 1 s", "the clock ticks while the door is open");
    await f.locator("button", { hasText: "close" }).click();
  }],
  ["ev-lists", "form", async (f, see) => {
    await f.locator("input[name=title]").fill("milk");
    await f.locator("input[name=title]").press("Enter");
    await see("1 left", "a todo added");
    await f.locator("li input[type=checkbox]").first().click();
    await see("0 left", "ticked by its own box");
  }],
];

for (const [id, has, act] of EXAMPLES) {
  const ctx = await browser.newContext({ viewport: { width: 1300, height: 900 } });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.goto(base + "/");
  await page.waitForSelector(".cell .cm-content");
  await page.selectOption("#examples", id);
  // the page's frame: the one that shows a BrowserPage
  let frame = null;
  for (let i = 0; i < 240 && !frame; i++) {
    for (const f of page.frames()) {
      if (f !== page.mainFrame() && await f.$(has).catch(() => null)) { frame = f; break; }
    }
    if (!frame) await page.waitForTimeout(500);
  }
  check(!!frame, `${id}: the last cell shows the page`);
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
  await act(frame, see);
  check(errors.length === 0, `${id}: nothing throws ${errors.length ? JSON.stringify(errors) : ""}`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
