// A page on events, clicked in the Application tab (headless Chromium, playwright-core). Run a
// local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/events.mjs http://127.0.0.1:8799
//
// A notebook of a counter and a to-do list whose rows fade out (`on_removed`) is typed in
// (each element that takes events an `EventHandler` whose `events` says the browser's kinds it
// takes: the counter its `Click`s, the list the form's `Submit`, a row's delete button its
// `Click`s; rows keyed by their `Submit`'s place). No cell names the page: the Application tab shows
// it ("The page"),
// and what the server answers is carried out on its frame with `GraphPatch.apply`, not drawn
// again:
// - a click on the counter is one `TextChange`, and the button shows the count;
// - a todo added is one `Insertion` of one row, by its key, and what was typed in the other
//   rows' boxes stays;
// - a row deleted leaves with its hook: a `FadeOut`, the row fading (`data-leaving`, its
//   opacity going to 0) before it is taken out;
// - the page's buttons look like buttons, and a click says at once that it is on its way;
// - the Events pane lists each settle, newest first, by kind and target, offers the kinds the
//   app takes from outside (Click, Submit; the page's watches are the library's `Changed`, which
//   the page's input takes as any event), each going by default to the input it is declared
//   for, and sends one (Submit, to the todos); nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

const PROGRAM = `include "html.graph";

Counter: EventHandler: Button: {
    event: Init | Click,
    count: events.len,
    inner: f"{count} clicks",
};
counter: Counter: { id };

Row: Li: {
    words:      Str,
    del:        Button: EventHandler: { id, event: Init | Click, class: "del", inner: "x" },
    deleted:    del.events.len > 0,
    on_removed: FadeOut: { ms: 400 },
    inner:      [Span: { inner: words }, Input: { class: "note" }, del],
};
Todos: EventHandler: Div: {
    event: Init | Submit,
    rows: OrderedMap: { pairs: [[added.place, Row: { id: id[added.place], words: added.target.value }] for added in events.reversed] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    inner: [
        Form: { inner: Input: { name: "title", id: "title" } },
        Ul: { id: "rows", inner: KeyedRows: { rows: kept } },
    ],
};
todos: Todos: { id };

page: BrowserPage: { id, inner: [counter, todos] };`;

const ctx = await browser.newContext({ viewport: { width: 1300, height: 900 } });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", e => errors.push(e.message));
page.on("dialog", d => d.accept());
// every answer to the page's events, in order
const answers = [];
page.on("response", async r => {
  // (an event nothing on the page takes, a key typed into a row's note, is dropped)
  if (r.url().includes("/api/page_event")) { try { const a = await r.json(); if (!a.dropped) answers.push(a); } catch (e) {} }
});
const until = async (f, ms = 60000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(100); } return false; };
await page.goto(base + "/");
await page.waitForSelector(".cell .cm-content");
await page.locator(".cell .cm-content").first().fill(PROGRAM);
// (the page no cell names: the Application tab's)
const frame = () => page.frameLocator("#evpage iframe.page");
check(await until(async () => await frame().locator("[data-at='counter']").count() === 1, 240000), "the page on events is shown in the Application tab");
check(await page.locator("#cells .cell iframe.page").count() === 0, "and in no cell");
check(await until(async () => (await frame().locator("[data-at='counter']").innerText()) === "0 clicks"), "the counter starts at 0");
const answered = async n => until(async () => answers.length >= n, 60000);

// the page's elements look like what they are: a button has a border and room around its words
check(await frame().locator("[data-at='counter']").evaluate(b => { const c = getComputedStyle(b); return parseFloat(c.borderTopWidth) > 0 && parseFloat(c.paddingLeft) >= 6 && c.cursor === "pointer"; }), "a button in the page looks like a button");
// a click on the counter: one TextChange; the button says at once that its event is on its way
check(await frame().locator("[data-at='counter']").evaluate(b => { b.click(); return b.hasAttribute("data-graph-busy"); }), "a click shows at once that it is on its way");
check(await answered(1), "the click is answered");
check(await until(async () => !(await frame().locator("[data-at='counter']").evaluate(b => b.hasAttribute("data-graph-busy")))), "and stops saying so once answered");
const a1 = answers[0] || {};
check(Array.isArray(a1.changes) && a1.changes.length === 1 && a1.changes[0].command === "TextChange", `a counter click is one TextChange (${JSON.stringify(a1.changes)})`);
check(await until(async () => (await frame().locator("[data-at='counter']").innerText()) === "1 clicks"), "the button shows 1 click");
check(typeof a1.event === "string" && /^Click: \{ to: page\.inner\[0\]/.test(a1.event), `the event handed in is the browser's click, to the counter (${a1.event})`);

// a todo added: one Insertion, of one row, by its key
const box = frame().locator("#title");
await box.fill("milk"); await box.press("Enter");
check(await answered(2), "the first todo is answered");
await until(async () => await frame().locator("#rows li").count() === 1);
await frame().locator("#rows li .note").first().fill("a note");
await box.fill("eggs"); await box.press("Enter");
check(await answered(3), "the second todo is answered");
const a3 = answers[2] || {};
const inserts = (a3.changes || []).filter(c => c.command === "Insertion");
check(inserts.length === 1 && /data-key="\d+"/.test(inserts[0].html) && (a3.changes || []).every(c => c.command === "Insertion"), `a todo added is one Insert of its row, by key (${JSON.stringify(a3.changes)})`);
check(await until(async () => await frame().locator("#rows li").count() === 2), "the list shows two rows");
check(await frame().locator("#rows li .note").first().inputValue() === "a note", "what was typed into the first row stays (the row was not drawn again)");

// a row deleted fades out by its hook
const firstKey = await frame().locator("#rows li").first().getAttribute("data-key");
await frame().locator(`#rows li[data-key='${firstKey}'] .del`).click();
check(await answered(4), "the delete is answered");
const a4 = answers[3] || {};
check((a4.changes || []).some(c => c.command === "FadeOut" && c.ms === 400 && JSON.stringify(c.at).includes(`{"key":"${firstKey}"}`)), `a delete is a FadeOut of the row, by its key (${JSON.stringify(a4.changes)})`);
check(await until(async () => await frame().locator(`#rows li[data-key='${firstKey}'][data-leaving]`).count() === 1, 2000), "the row is leaving (still there while it fades)");
const opacity = await frame().locator(`#rows li[data-key='${firstKey}']`).evaluate(e => getComputedStyle(e).opacity).catch(() => "gone");
check(opacity !== "1", `it fades (opacity ${opacity})`);
check(await until(async () => await frame().locator("#rows li").count() === 1, 3000), "then it is taken out");
check((await frame().locator("#rows li span").first().innerText()) === "eggs", "the other row stays");

// the Application tab's Events pane: a row a settle, newest on top, each event by its kind
// and where it went (not by its place in the page)
const rows = page.locator("#evlog .ev-row");
check(await until(async () => await rows.count() === 4), `the Events pane has a row for each event (${await rows.count()})`);
const firstSent = await rows.last().locator(".ev-sent").innerText();
check(/Click/.test(firstSent) && /counter/.test(firstSent) && !/page\.view/.test(await page.locator("#evlog").innerText()), `a click is shown as its kind and where it went (${firstSent})`);
check(/Click/.test(await rows.first().locator(".ev-sent").innerText()) && /FadeOut/.test(await rows.first().locator(".ev-out").innerText()), `the newest is on top, with the page's commands (${await rows.first().innerText()})`);
// (the kinds come with the program's view, worked out once the program has started)
await until(async () => await page.locator("#evkinds .ev-kind").count() > 0, 120000);
const kinds = await page.locator("#evkinds .ev-kind:not(.ev-inside)").allInnerTexts();
check(["Click", "Submit"].every(x => kinds.includes(x)), `the picker offers the kinds the app takes from outside (${kinds})`);
const inside = await page.locator("#evkinds .ev-kind.ev-inside").allInnerTexts();
check(!inside.includes("Submit") && !inside.includes("Click"), `the kinds the app takes from outside are not among those it sends to itself (${inside})`);
// one sent from the pane: Submit, to the todos (where Submit goes by default), with its value
await page.locator("#evkinds .ev-kind", { hasText: /^Submit$/ }).click();
const to = page.locator('#evfields .vfield[data-f="to"] select').first();
if (await to.count()) check(/todos/.test(await to.evaluate(s => s.options[s.selectedIndex]?.textContent || "")), "Submit goes to the todos unless told otherwise");
await page.locator('#evfields .vfield[data-f="target"] :is(input, textarea)').first().fill('{ value: "bread", checked: false }');
await page.click("#evsend");
check(await until(async () => await frame().locator("#rows li").count() === 2 && /bread/.test(await frame().locator("#rows").innerText())), "a Submit sent from the pane adds a row to the page");
check(await until(async () => /Submit/.test(await rows.first().locator(".ev-sent").innerText()) && /bread/.test(await rows.first().locator(".ev-sent").innerText())), "and is the newest row");
await frame().locator("[data-at='counter']").click();
check(await until(async () => (await frame().locator("[data-at='counter']").innerText()) === "2 clicks"), "a click after it counts on");

check(errors.length === 0, `nothing throws ${JSON.stringify(errors)}`);
await ctx.close();
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
