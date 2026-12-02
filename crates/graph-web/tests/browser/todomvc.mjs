// The TodoMVC example, clicked in the notebook's page frame (headless Chromium,
// playwright-core), at desktop and phone width. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/todomvc.mjs http://127.0.0.1:8799
//
// The example is picked from the Examples menu; the last cell shows the page. In its frame:
// daisyUI's styles apply (a button, the card, in the light and the dark theme), a todo is
// added with Enter, ticked, all ticked and back, edited by double-click (Enter keeps, Escape
// forgets, empty words delete), deleted, filtered, and the completed ones cleared; the page
// fits a phone's width. `SHOTS=dir` saves screenshots.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

for (const [label, viewport] of [["desktop", { width: 1300, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport, hasTouch: label === "phone" });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  if (process.env.DEBUG) {
    page.on("request", r => { if (r.url().includes("/api/page_event")) console.log("  >", r.postData()); });
    page.on("response", async r => { if (r.url().includes("/api/page_event")) console.log("  <", (await r.text()).slice(0, 60)); });
    page.on("console", m => { if (!m.text().includes("Blocked")) console.log("  console:", m.text()); });
  }
  await page.goto(base + "/");
  await page.waitForSelector(".cell .cm-content");
  await page.selectOption("#examples", "todomvc");
  // the page's frame: the one whose document has the app
  let frame = null;
  for (let i = 0; i < 240 && !frame; i++) {
    for (const f of page.frames()) {
      if (await f.$("#todoapp").catch(() => null)) { frame = f; break; }
    }
    if (!frame) await page.waitForTimeout(500);
  }
  check(!!frame, `${label}: the page is shown (in the Application tab, or a cell)`);
  if (!frame) { await ctx.close(); continue; }
  const frameEl = await frame.frameElement();
  await frameEl.scrollIntoViewIfNeeded();
  // waits until the frame's app says so (asked every 100 ms: the frame runs no script of
  // its own, so Playwright's waitForFunction never fires in it)
  const until = async (fn, arg, what) => {
    let ok = false;
    for (let t = 0; t < 300 && !ok; t++) {
      ok = await frame.evaluate(fn, arg).catch(() => false);
      if (!ok) await page.waitForTimeout(100);
    }
    check(ok, `${label}: ${what}`);
    return ok;
  };
  const rows = () => frame.$$eval("#todo-list li", lis => lis.map(li => (li.classList.contains("tm-done") ? "[x] " : "") + (li.querySelector(".tm-title")?.textContent ?? "(editing)")));
  const count = () => frame.$eval("#todo-count", e => e.textContent).catch(() => "");
  const style = (sel, prop) => frame.$eval(sel, (e, p) => getComputedStyle(e)[p], prop);

  // daisyUI applies in the frame: the Add button is a primary btn, the card is rounded
  const addBg = await style(".tm-entry .btn-primary", "backgroundColor");
  const addPad = await style(".tm-entry .btn-primary", "paddingLeft");
  check(addBg !== "rgba(0, 0, 0, 0)" && addBg !== "rgb(239, 239, 239)" && parseFloat(addPad) >= 8, `${label}: daisyUI's btn-primary styles the Add button (${addBg}, padding ${addPad})`);
  const radius = await style(".tm-card", "borderTopLeftRadius");
  check(parseFloat(radius) > 0, `${label}: the card is a daisyUI card (radius ${radius})`);
  const lightCard = await style(".tm-card", "backgroundColor");

  // add with Enter; empty words add nothing
  const box = frame.locator(".tm-new");
  await box.fill("Buy milk"); await box.press("Enter");
  await until(() => document.querySelectorAll("#todo-list li").length === 1, null, "Enter adds a todo");
  await box.fill("Walk the dog"); await box.press("Enter");
  await until(() => document.querySelectorAll("#todo-list li").length === 2, null, "a second todo");
  check(JSON.stringify(await rows()) === JSON.stringify(["Buy milk", "Walk the dog"]), `${label}: in the order added ${JSON.stringify(await rows())}`);
  check((await count()) === "2 items left", `${label}: 2 items left`);
  check(await box.inputValue() === "", `${label}: the box is emptied`);

  // tick one
  await frame.locator("#todo-list li:nth-of-type(1) input[type=checkbox]").click();
  await until(() => document.querySelector("#todo-count")?.textContent === "1 item left", null, "ticking a todo: 1 item left");
  check(await frame.$eval("#todo-list li:nth-of-type(1)", e => e.classList.contains("tm-done") && getComputedStyle(e.querySelector(".tm-title")).textDecorationLine === "line-through"), `${label}: a done todo is struck through`);
  check(await frame.$eval("#todo-list li:nth-of-type(1) input[type=checkbox]", e => e.checked), `${label}: its box is ticked`);

  // toggle all, and back
  await frame.locator("[data-key='toggle-all']").click();
  await until(() => document.querySelector("#todo-count")?.textContent === "0 items left", null, "toggle all: every todo done");
  await frame.locator("[data-key='toggle-all']").click();
  await until(() => document.querySelector("#todo-count")?.textContent === "2 items left", null, "toggle all again: none done");

  // edit by double-click: the box opens with the focus; Enter keeps
  await frame.locator("#todo-list li:nth-of-type(2) .tm-title").dblclick();
  await until(() => document.activeElement?.matches?.("#todo-list li:nth-of-type(2) input.tm-edit-box"), null, "a double-click opens a box with the focus");
  await frame.locator("#todo-list li:nth-of-type(2) input.tm-edit-box").fill("Walk the cat");
  await frame.locator("#todo-list li:nth-of-type(2) input.tm-edit-box").press("Enter");
  await until(() => document.querySelector("#todo-list li:nth-of-type(2) .tm-title")?.textContent === "Walk the cat", null, "Enter keeps the words");
  // Escape forgets
  await frame.locator("#todo-list li:nth-of-type(2) .tm-title").dblclick();
  await until(() => document.activeElement?.matches?.("#todo-list li:nth-of-type(2) input.tm-edit-box"), null, "the box opens again");
  await frame.locator("#todo-list li:nth-of-type(2) input.tm-edit-box").fill("something else");
  await frame.locator("#todo-list li:nth-of-type(2) input.tm-edit-box").press("Escape");
  await until(() => document.querySelector("#todo-list li:nth-of-type(2) .tm-title")?.textContent === "Walk the cat", null, "Escape forgets what was typed");
  // a box left (a click elsewhere) keeps its words
  await frame.locator("#todo-list li:nth-of-type(1) .tm-title").dblclick();
  await until(() => !!document.querySelector("#todo-list li:nth-of-type(1) input.tm-edit-box"), null, "editing the first");
  await frame.locator("#todo-list li:nth-of-type(1) input.tm-edit-box").fill("Buy oat milk");
  await frame.locator(".tm-h1").click();
  await until(() => document.querySelector("#todo-list li:nth-of-type(1) .tm-title")?.textContent === "Buy oat milk", null, "leaving the box keeps its words");
  // empty words delete
  await box.fill("Temporary"); await box.press("Enter");
  await until(() => document.querySelectorAll("#todo-list li").length === 3, null, "a third todo");
  // (a todo is known by where its event is among the events the list heard, so the third is found by where it is)
  const third = "#todo-list li:nth-of-type(3)";
  await frame.locator(`${third} .tm-title`).dblclick();
  await until(s => !!document.querySelector(`${s} input.tm-edit-box`), third, "editing the third");
  await frame.locator(`${third} input.tm-edit-box`).fill("");
  await frame.locator(`${third} input.tm-edit-box`).press("Enter");
  await until(() => document.querySelectorAll("#todo-list li").length === 2, null, "empty words delete the todo");

  // delete with ✕
  await box.fill("Gone soon"); await box.press("Enter");
  if (!await until(() => document.querySelectorAll("#todo-list li").length === 3, null, "a fourth todo")) console.log("rows:", await frame.evaluate(() => document.querySelector(".card-body").innerHTML.replace(/<style>.*<\/style>/, "").slice(0, 1500)));
  await frame.locator(`${third} .tm-destroy`).click();
  await until(() => document.querySelectorAll("#todo-list li").length === 2, null, "✕ deletes it");

  // filters
  await frame.locator("#todo-list li:nth-of-type(1) input[type=checkbox]").click();
  await until(() => document.querySelector("#todo-count")?.textContent === "1 item left", null, "one done again");
  await frame.locator("[data-key='filters'] [data-key='active']").click();
  await until(() => document.querySelectorAll("#todo-list li").length === 1 && document.querySelector("#todo-list .tm-title")?.textContent === "Walk the cat", null, "Active shows the one not done");
  check(await frame.$eval("[data-key='filters'] [data-key='active']", e => e.classList.contains("tab-active")), `${label}: its tab is open`);
  await frame.locator("[data-key='filters'] [data-key='completed']").click();
  await until(() => document.querySelectorAll("#todo-list li").length === 1 && document.querySelector("#todo-list .tm-title")?.textContent === "Buy oat milk", null, "Completed shows the one done");
  await frame.locator("[data-key='filters'] [data-key='all']").click();
  await until(() => document.querySelectorAll("#todo-list li").length === 2, null, "All shows both");

  // clear completed
  await frame.locator("[data-key='clear']").click();
  await until(() => document.querySelectorAll("#todo-list li").length === 1 && !document.querySelector("[data-key='clear']"), null, "Clear completed takes the done one away");

  // the phone: nothing is wider than the frame
  const wide = await frame.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  check(wide <= 0, `${label}: the page fits the frame's width (${wide}px over)`);
  if (process.env.SHOTS) await frameEl.screenshot({ path: `${process.env.SHOTS}/todomvc-${label}-light.png` });

  // the dark theme
  await frame.locator("[data-key='theme']").click();
  await until(() => document.querySelector("#todoapp")?.dataset.theme === "dark", null, "the switch turns the dark theme on");
  const darkCard = await style(".tm-card", "backgroundColor");
  const darkBg = await style(".tm-entry .btn-primary", "backgroundColor");
  check(darkCard !== lightCard, `${label}: the card is dark (${lightCard} -> ${darkCard})`);
  check(darkBg !== "rgba(0, 0, 0, 0)", `${label}: daisyUI styles the button in the dark theme too (${darkBg})`);
  if (process.env.SHOTS) await frameEl.screenshot({ path: `${process.env.SHOTS}/todomvc-${label}-dark.png` });
  await frame.locator("[data-key='theme']").click();
  await until(() => document.querySelector("#todoapp")?.dataset.theme === "light", null, "and off");

  check(errors.length === 0, `${label}: no error reached the page ${errors.length ? JSON.stringify(errors) : ""}`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
