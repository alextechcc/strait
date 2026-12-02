// Regressions found by a bug hunt of the notebook (headless Chromium, playwright-core).
// Not a cargo test: it needs a browser. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/regressions.mjs http://127.0.0.1:8799
//
// It checks that
// - the Docs pane loads when its tab is brought forward (it stayed at "loading…");
// - (there is no Runtime mode any more: the notebook is always live) a
//   cell is not moved, Tab completes nothing;
// - the prelude's tab and a pinned Rust tab take no cell: no +, and A/B/D D/M/Shift+Enter
//   leave them as they are;
// - a cell moved up is moved in the session too (it is where it was put after a reload);
// - an example picked while an empty file tab is shown starts a notebook of its own;
// - Tab completes a name defined in the cell being written;
// - a number typed as `1e3` into a number box is given as the language writes it;
// - a cell that shows a set (a definition, an input) shows it, and only what follows from
//   the inputs waits for them;
// - what is typed into a row just added to a list replaces the value the row starts at;
// - the Docs pane's back leaves a search;
// - the marks of the selection follow the text when the notebook's width changes;
// - going to a name (from the Application to the Notebook behind it, after the window was
//   narrowed) and clicks in the other panes scroll nothing that is not meant to scroll, and
//   the page scrolls back to its top;
// - a change of an input of the reactive page is shown in under PAGE_CHANGE_MS (500 ms by
//   default), the median of several changes.
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const settle = (page, ms = 900) => page.waitForTimeout(ms);
const texts = page => page.locator(".cell .cm-content").evaluateAll(ts => ts.map(t => t.value));
// (a tab's name: its label, without the ✕ a file's tab has)
const tabNames = page => page.locator("#tabbar [role=tab] .tlabel").allInnerTexts();
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "graph-web-"));

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 } });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", e => errors.push(e.message));
let answer = "my.graph";
page.on("dialog", d => d.accept(answer));
await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
const fresh = async () => {
  await page.click("#reset"); await settle(page, 600);
};
const first = () => page.locator(".cell .cm-content").first();

// ---- the Docs pane loads when its tab is brought forward
await page.locator("#work .dv-tab", { hasText: "Docs" }).click(); await settle(page, 2000);
check(await page.locator("#docsbody a[data-item]").count() > 0, `the Docs pane loads when its tab is clicked (${(await page.locator("#docsbody").innerText()).slice(0, 30).replace(/\n/g, " ")})`);
// back leaves a search
await page.locator("#docsbody .docside a[data-item]").first().click(); await settle(page, 700);
const item = await page.locator("#docsbody .doc-def").first().innerText();
await page.locator("#docsbody .docside a[data-item]").nth(2).click(); await settle(page, 700);
await page.fill("#docsq", "sort"); await settle(page, 1500);
check(/Results/.test(await page.locator("#docsbody h2").first().innerText()), "the Docs search shows its results");
await page.click("#docsprev"); await settle(page, 800);
check((await page.inputValue("#docsq")) === "" && (await page.locator("#docsbody .doc-def").first().innerText()) === item, "back leaves the search and shows the page before");
await page.locator("#work .dv-tab", { hasText: "Rust: Types" }).click();

// ---- Tab completes a name of the cell being written
await fresh();
await first().fill("price: Int32;\ntotal: pri"); await settle(page, 1000);
await first().click(); await page.keyboard.press("Control+End"); await page.keyboard.press("Tab"); await settle(page, 700);
check((await texts(page))[0] === "price: Int32;\ntotal: price", `Tab completes a name the cell being written defines (${JSON.stringify((await texts(page))[0])})`);
await page.keyboard.type(" + 1;"); await settle(page, 1200);

// a number as a number box takes it
await page.locator('#cells .row.inp[data-p="price"] input').fill("1e3"); await settle(page, 1500);
const hints = await page.locator(".hint .hn").evaluateAll(hs => hs.map(h => h.dataset.p + "=" + h.querySelector(".hv")?.textContent));
check(hints.includes("price=1000") && hints.includes("total=1001"), `a number typed as 1e3 is given as 1000 (${JSON.stringify(hints)}, ${JSON.stringify(await page.locator(".inwhy").allInnerTexts())})`);

// ---- the prelude's tab takes no cell
await fresh();
await page.locator("#tabbar [role=tab]", { hasText: "prelude" }).click(); await settle(page, 800);
check(!(await page.locator("#addcell").isVisible()), "the prelude's tab has no + (add a cell)");
const prelude = (await texts(page))[0].length;
await first().click({ position: { x: 100, y: 30 } }); await page.keyboard.press("Shift+Enter"); await settle(page, 900);
await page.locator(".cell").first().focus();
for (const k of ["b", "a", "m", "d", "d"]) await page.keyboard.press(k);
await settle(page, 500);
check((await page.locator(".cell").count()) === 1 && (await texts(page))[0].length === prelude && !(await page.locator(".cell.mdcell").count()), "Shift+Enter, A, B, M and D D leave the prelude's tab as it is");
await page.locator("#tabbar [role=tab]").first().click(); await settle(page, 300);
check(await page.locator("#addcell").isVisible(), "the notebook has its + again");

// ---- a cell moved stays moved after a reload
await first().fill("a: 1;"); await first().press("Shift+Enter"); await settle(page, 900);
await page.locator(".cell .cm-content").nth(1).fill("b: 2;"); await settle(page, 1200);
await page.locator(".cell").nth(1).hover(); await page.locator(".cell").nth(1).locator('[data-a="more"]').click();
await page.locator("#ctxmenu button", { hasText: "Move up" }).click(); await settle(page, 1500);
await page.reload(); await page.waitForSelector(".cell .cm-content"); await settle(page, 800);
check(JSON.stringify(await texts(page)) === JSON.stringify(["b: 2;", "a: 1;"]), `a cell moved up is where it was put after a reload (${JSON.stringify(await texts(page))})`);

// ---- a pinned Rust tab takes no cell
await fresh();
await first().fill("scale: { x: Int32, by: Int32, out: x * by };\nscale.build.visible: true;"); await settle(page, 1500);
await first().evaluate(t => { t.focus(); t.setSelectionRange(2, 2); });
await page.keyboard.press("Alt+r"); await settle(page, 2500);
await page.locator('.rustpane[data-kind="types"] [data-r="pin"]').click(); await settle(page, 600);
check((await page.locator(".rotab").count()) === 1 && !(await page.locator("#addcell").isVisible()), `a pinned Rust tab has no + (${await tabNames(page)})`);
await page.locator('#tabbar .tab[aria-selected="true"] .tclose').click(); await settle(page, 500);

// ---- an example picked while an empty file tab is shown starts a notebook of its own
await fresh();
await first().fill("mine: 42;"); await settle(page, 900);
await page.locator(".tabadd").click(); await settle(page, 600);
check((await tabNames(page)).includes("my.graph"), "a file tab is added");
await page.selectOption("#examples", "hello"); await settle(page, 3000);
const after = await texts(page);
check(!after.some(t => t.includes("mine: 42")) && !(await tabNames(page)).includes("my.graph") && after.length > 3, `the example replaces the notebook and its files (${after.length} cells, tabs ${await tabNames(page)})`);

// ---- a cell that shows a set shows it; what follows from the inputs waits for them
answer = undefined;
await page.locator("#tabbar [role=tab]").first().click();
await page.selectOption("#examples", "inputs"); await settle(page, 3500);
const outs = () => page.locator(".cell:not(.mdcell)").evaluateAll(cs => cs.map(c => [c.querySelector(".cm-content").value.trim().split("\n").pop().slice(0, 12), (c.querySelector(".out").innerText || "").replace(/\s+/g, " ").trim()]));
const shows = (list, last, re) => list.some(([l, o]) => l.startsWith(last) && re.test(o));
{
  const o = await outs();
  check(shows(o, "Item:", /^Item: \{ name: Str/), `a definition shows its set (${JSON.stringify(o.map(x => x[1].slice(0, 24)))})`);
  check(shows(o, "label:", /^waiting for its inputs/), `a name that follows from inputs the program has not taken waits for them`);
}

// ---- what is typed into a list's empty row is a member: nothing it starts at is typed after
await fresh();
await first().fill("nums: [Int32; _];\nall: { nums, s: nums.sum };"); await settle(page, 1200);
await settle(page, 2500);
await page.locator('#cells .row.inp[data-p="nums"] .vrow.vnew :is(input, textarea).v').click(); await settle(page, 300);
await page.keyboard.type("12", { delay: 40 }); await settle(page, 900);
await page.keyboard.press("Enter"); await settle(page, 300);
await page.keyboard.type("-5", { delay: 40 }); await settle(page, 1200);
const sum = await page.locator(".hint .hn").evaluateAll(hs => hs.map(h => h.dataset.p + "=" + h.querySelector(".hv")?.textContent));
check(sum.includes("nums=[12, -5]") && sum.includes("all.s=7"), `what is typed into a new row of a list takes the place of what the row starts at (${JSON.stringify(sum)})`);

// ---- the marks of the selection follow the text when the width changes
await fresh();
await first().fill("price: 12; // the price of one thing, written with a long comment so that the line wraps when the notebook is narrow, and more words, and more words still\nqty: 3;\ntotal: price * qty;"); await settle(page, 1200);
await first().evaluate(t => { const i = t.value.lastIndexOf("price") + 2; t.focus(); t.setSelectionRange(i, i); });
await page.keyboard.press("Shift+F12"); await settle(page, 900);
const marks = () => page.evaluate(() => {
  const d = document.querySelector(".cell"), view = d.querySelector(".cm-editor").cmView, ed = d.querySelector(".ed").getBoundingClientRect(), v = d.querySelector(".cm-content").value;
  // where the text's own characters are drawn (the DOM's range over them)
  const at = i => { const p = view.domAtPos(i), r = document.createRange(); r.setStart(p.node, p.offset); const e = view.domAtPos(i + 5); r.setEnd(e.node, e.offset); const q = r.getClientRects()[0] || r.getBoundingClientRect(); return [Math.round(q.left - ed.left), Math.round(q.top - ed.top)]; };
  return { have: [...d.querySelectorAll(".occ")].map(m => [Math.round(parseFloat(m.style.left)), Math.round(parseFloat(m.style.top))]), want: [at(0), at(v.lastIndexOf("price"))] };
});
const m1 = await marks();
check(JSON.stringify(m1.have) === JSON.stringify(m1.want), `the uses of a name are marked where they are (${JSON.stringify(m1)})`);
await page.setViewportSize({ width: 950, height: 900 }); await settle(page, 900);
const m2 = await marks();
check(JSON.stringify(m2.have) === JSON.stringify(m2.want) && JSON.stringify(m2.want) !== JSON.stringify(m1.want), `and where they are after the notebook's width changed (${JSON.stringify(m2)})`);

// ---- going to a name never scrolls what holds the panes
// Dockview leaves a pane that is behind another where it was last shown; once its group has
// moved (here the window is narrowed), the pane sticks out past #work until it is brought
// forward. Going to a name in the Notebook (a tab behind the Application) scrolled into view
// at once, and that scrolled #work sideways (overflow:hidden still lets a script scroll it):
// the whole dock moved left, and nothing could scroll it back.
{
  const c2 = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  const p2 = await c2.newPage();
  p2.on("pageerror", e => errors.push(e.message));
  await p2.goto(base + "/"); await p2.waitForSelector(".cell .cm-content");
  await p2.selectOption("#examples", "sensor"); await settle(p2, 3500);
  const tab = t => p2.locator("#work .dv-tab", { hasText: t }).first();
  await tab("Graph").dragTo(tab("Notebook")); await settle(p2, 600);
  await tab("Notebook").dragTo(tab("Application")); await settle(p2, 600);
  await p2.selectOption("#panels", "application"); await settle(p2, 600);
  await p2.setViewportSize({ width: 1000, height: 800 }); await settle(p2, 1200);
  // every box that has moved though it is not one that scrolls (overflow auto or scroll)
  const moved = () => p2.evaluate(() => {
    const out = [];
    if (scrollX || scrollY) out.push(`the window (${scrollX}, ${scrollY})`);
    for (const el of [document.documentElement, document.body, ...document.querySelectorAll("body *")]) {
      // (Dockview's row of tabs scrolls itself sideways, with its own bar)
      if (!(el.scrollTop || el.scrollLeft) || el.classList.contains("dv-tabs-container")) continue;
      const s = getComputedStyle(el), scrolls = v => v === "auto" || v === "scroll";
      if ((el.scrollTop && !scrolls(s.overflowY)) || (el.scrollLeft && !scrolls(s.overflowX)) || el === document.body || el === document.documentElement)
        out.push(`${el.tagName.toLowerCase()}${el.id ? "#" + el.id : ""}.${[...el.classList].join(".")} (${el.scrollLeft}, ${el.scrollTop})`);
    }
    return out;
  });
  const bad = [];
  const names = p2.locator("#apexports button.ap-n");
  for (let k = 0, n = Math.min(await names.count(), 6); k < n; k++) {
    await p2.selectOption("#panels", "application"); await settle(p2, 400);
    const label = await names.nth(k).innerText();
    await names.nth(k).click(); await settle(p2, 900);
    for (const m of await moved()) bad.push(`${label}: ${m}`);
  }
  check(await p2.locator("#cellsview").evaluate(v => v.scrollTop > 0), "going to a name in the Application scrolls the Notebook to it");
  check(bad.length === 0, `and scrolls nothing that is not meant to scroll ${bad.length ? JSON.stringify(bad.slice(0, 4)) : ""}`);
  // a click in each of the other panes moves nothing either
  const other = [];
  for (const [pane, sel] of [["docs", "#docsbody a[data-item]"], ["book", "#bookbody a[data-path]"], ["rusttypes", '.rustpane[data-kind="types"] button:visible'], ["graph", "#viz button:visible"], ["notebook", "#cells .hint .hn"]]) {
    await p2.selectOption("#panels", pane); await settle(p2, 1500);
    const els = p2.locator(sel);
    for (let k = 0, n = Math.min(await els.count(), 3); k < n; k++) {
      if (!(await els.nth(k).isVisible())) continue;
      await els.nth(k).click({ timeout: 2000 }).catch(() => {}); await settle(p2, 500);
      await p2.keyboard.press("Escape");
      for (const m of await moved()) other.push(`${pane}: ${m}`);
    }
  }
  check(other.length === 0, `a click in the Docs, the Book, the Rust, the Graph or the Notebook scrolls nothing that is not meant to scroll ${other.length ? JSON.stringify(other.slice(0, 4)) : ""}`);
  // the page can still be scrolled back to its top: the Notebook to its first cell, and the
  // dock where it belongs
  await p2.selectOption("#panels", "notebook"); await settle(p2, 600);
  const view = await p2.locator("#cellsview").boundingBox();
  await p2.mouse.move(view.x + view.width / 2, view.y + view.height / 2);
  for (let k = 0; k < 40; k++) await p2.mouse.wheel(0, -2000);
  await settle(p2, 800);
  const back = await p2.evaluate(() => {
    const work = document.getElementById("work"), w = work.getBoundingClientRect(), tabs = [...document.querySelectorAll("#work .dv-tabs-and-actions-container")].map(t => t.getBoundingClientRect());
    return { top: document.getElementById("cellsview").scrollTop, work: [work.scrollLeft, work.scrollTop],
             tabsTop: Math.round(Math.min(...tabs.map(t => t.top)) - w.top), tabsLeft: Math.round(Math.min(...tabs.map(t => t.left)) - w.left) };
  });
  check(back.top === 0 && back.work[0] === 0 && back.work[1] === 0 && back.tabsTop === 0 && back.tabsLeft === 0, `the page scrolls back to its top, the dock where it belongs (${JSON.stringify(back)})`);
  await c2.close();
}

// ---- a change of an input of the reactive page is shown soon: the median of several changes
// (time from the change to the page in the Application tab showing it) is under
// PAGE_CHANGE_MS, 500 ms by default (once 1 to 5 s: each change compiled the program afresh
// several times, in a new process each)
{
  const ctx2 = await browser.newContext({ viewport: { width: 1600, height: 1000 } });
  const p2 = await ctx2.newPage();
  p2.on("pageerror", e => errors.push(e.message));
  const until = async (f, ms) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await p2.waitForTimeout(10); } return false; };
  await p2.goto(base + "/"); await p2.waitForSelector(".cell .cm-content");
  await p2.selectOption("#examples", "page");
  const row = p => p2.locator(`#apexports .row.inp[data-p="${p}"]`);
  const shown = () => p2.frameLocator('#apexports .ap-out[data-o="html"] iframe').locator("body").innerText({ timeout: 200 });
  await until(async () => await row("users").locator("input").count() >= 2, 120000);
  const users = row("users").locator("input");
  await users.nth(0).fill("u1"); await users.nth(1).fill("Ann");
  await until(async () => await users.count() >= 4, 60000);
  await users.nth(2).fill("u2"); await users.nth(3).fill("Bob");
  const selected = () => row("selected").locator("select").first();
  await until(async () => (await selected().locator("option").count()) === 2, 60000);
  await selected().selectOption({ label: '"u1"' });
  const ready = await until(async () => /Profile: Ann/.test(await shown()), 120000);
  check(ready, `the reactive page shows the user picked (${(await shown().catch(() => "")).replace(/\n/g, " | ")})`);
  const times = [];
  const change = async (set, want) => {
    await p2.waitForTimeout(400);
    const t = Date.now();
    await set();
    const ok = await until(async () => want.test(await shown()), 20000);
    times.push(ok ? Date.now() - t : Infinity);
  };
  for (let k = 0; k < 3; k++) {
    await change(() => selected().selectOption({ label: '"u2"' }), /Profile: Bob/);
    await change(() => selected().selectOption({ label: '"u1"' }), /Profile: Ann/);
  }
  await change(() => users.nth(1).fill("Annie"), /Profile: Annie/);
  await change(() => users.nth(1).fill("Ann"), /Profile: Ann\b(?!ie)/);
  times.sort((a, b) => a - b);
  const median = times[times.length >> 1], bound = +(process.env.PAGE_CHANGE_MS || 500);
  check(median <= bound, `a change of an input of the reactive page is shown in ${median} ms (median; bound ${bound} ms; each: ${times.join(" ")})`);
  await ctx2.close();
}

check(errors.length === 0, `no error reached the page ${errors.length ? JSON.stringify(errors) : ""}`);
await browser.close();
fs.rmSync(tmp, { recursive: true, force: true });
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
