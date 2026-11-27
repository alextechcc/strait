// A page on events, clicked in a cell's frame (headless Chromium, playwright-core). Run a
// local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/events.mjs http://127.0.0.1:8799
//
// A notebook of a counter and a to-do list whose rows fade out (`on_removed`) is typed in;
// its page (`BrowserPage`) is clicked, and what the server answers is carried out on the
// frame with `GraphPatch.apply`, not drawn again:
// - a click on the counter is one `SetText`, and the button shows the count;
// - a todo added is one `Insert` of one row, by its key, and what was typed in the other
//   rows' boxes stays;
// - a row deleted leaves with its hook: a `FadeOut`, the row fading (`data-leaving`, its
//   opacity going to 0) before it is taken out;
// - the page's Graph view is the log of events; nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

const PROGRAM = `include "html.graph";

Clicked: { id };
Counter: Receiver: Component: {
    count: events_in.len,
    view:  button: { id: "count", onclick: Clicked, body: f"{count} clicks" },
};
counter: Counter: { id };

Add:    { id, value: Str };
Delete: { id };
Row: Receiver: Component: {
    title:   Str,
    deleted: events_in is [.._, _: Delete, .._],
    view:    li: { on_removed: FadeOut: { ms: 400 }, body: [
        span: { body: title },
        input: { class: "note" },
        button: { class: "del", onclick: Delete, body: "x" },
    ] },
};
Todos: Receiver: Component: {
    adds: [added for added: Add in events_in],
    rows: OrderedMap: { pairs: [[n, Row: { id: id[n], title: adds[n].value }] for n in 0..adds.len] },
    kept: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in rows.pairs] },
    view: div: { body: [
        form: { onsubmit: Add, body: input: { name: "title", id: "title" } },
        ul: { id: "rows", body: (keyed_rows: { rows: kept }).shown },
    ] },
};
todos: Todos: { id };

page: BrowserPage: { id, view: div: { body: [counter, todos] } }`;

const ctx = await browser.newContext({ viewport: { width: 1300, height: 900 } });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", e => errors.push(e.message));
page.on("dialog", d => d.accept());
// every answer to the page's events, in order
const answers = [];
page.on("response", async r => {
  if (r.url().includes("/api/page_event")) { try { answers.push(await r.json()); } catch (e) {} }
});
const until = async (f, ms = 60000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(100); } return false; };
await page.goto(base + "/");
await page.waitForSelector(".cell .cm-content");
await page.locator(".cell .cm-content").first().fill(PROGRAM);
const frame = () => page.locator("#cells .cell:has(iframe.page)").last().frameLocator("iframe.page");
check(await until(async () => await frame().locator("#count").count() === 1, 240000), "the page on events is shown in its cell");
check(await until(async () => (await frame().locator("#count").innerText()) === "0 clicks"), "the counter starts at 0");
const answered = async n => until(async () => answers.length >= n, 60000);

// a click on the counter: one SetText
await frame().locator("#count").click();
check(await answered(1), "the click is answered");
const a1 = answers[0] || {};
check(Array.isArray(a1.changes) && a1.changes.length === 1 && a1.changes[0].command === "SetText", `a counter click is one SetText (${JSON.stringify(a1.changes)})`);
check(await until(async () => (await frame().locator("#count").innerText()) === "1 clicks"), "the button shows 1 click");
check(typeof a1.event === "string" && a1.event.includes("onclick"), `the event handed in is the button's handler (${a1.event})`);

// a todo added: one Insert, of one row, by its key
const box = frame().locator("#title");
await box.fill("milk"); await box.press("Enter");
check(await answered(2), "the first todo is answered");
await until(async () => await frame().locator("#rows li").count() === 1);
await frame().locator("#rows li .note").first().fill("a note");
await box.fill("eggs"); await box.press("Enter");
check(await answered(3), "the second todo is answered");
const a3 = answers[2] || {};
const inserts = (a3.changes || []).filter(c => c.command === "Insert");
check(inserts.length === 1 && /data-key="1"/.test(inserts[0].html) && (a3.changes || []).every(c => c.command === "Insert"), `a todo added is one Insert of its row, by key (${JSON.stringify(a3.changes)})`);
check(await until(async () => await frame().locator("#rows li").count() === 2), "the list shows two rows");
check(await frame().locator("#rows li .note").first().inputValue() === "a note", "what was typed into the first row stays (the row was not drawn again)");

// a row deleted fades out by its hook
await frame().locator("#rows li[data-key='0'] .del").click();
check(await answered(4), "the delete is answered");
const a4 = answers[3] || {};
check((a4.changes || []).some(c => c.command === "FadeOut" && c.ms === 400 && JSON.stringify(c.at).includes('{"key":"0"}')), `a delete is a FadeOut of the row, by its key (${JSON.stringify(a4.changes)})`);
check(await until(async () => await frame().locator("#rows li[data-key='0'][data-leaving]").count() === 1, 2000), "the row is leaving (still there while it fades)");
const opacity = await frame().locator("#rows li[data-key='0']").evaluate(e => getComputedStyle(e).opacity).catch(() => "gone");
check(opacity !== "1", `it fades (opacity ${opacity})`);
check(await until(async () => await frame().locator("#rows li").count() === 1, 3000), "then it is taken out");
check((await frame().locator("#rows li span").first().innerText()) === "eggs", "the other row stays");

// the Graph view is the log
const cell = page.locator("#cells .cell:has(iframe.page)").last();
await cell.locator(".viewtabs button[data-v='Graph']").click();
const graph = await cell.locator(".viewsrc").innerText();
check(/the events so far/.test(graph) && /Clicked/.test(graph) && /Delete/.test(graph), `the Graph view is the log of events (${graph.slice(0, 200)}…)`);

check(errors.length === 0, `nothing throws ${JSON.stringify(errors)}`);
await ctx.close();
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
