// Regressions found by a bug hunt of the notebook (headless Chromium, playwright-core).
// Not a cargo test: it needs a browser. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/regressions.mjs http://127.0.0.1:8799
//
// It checks that
// - the Docs pane loads when its tab is brought forward (it stayed at "loading…");
// - in Runtime nothing changes the program: Shift+Enter on the last cell adds no cell, a
//   cell is not moved, Tab completes nothing;
// - the prelude's tab and a pinned Rust tab take no cell: no +, and A/B/D D/M/Shift+Enter
//   leave them as they are;
// - a cell moved up is moved in the session too (it is where it was put after a reload);
// - an example picked while an empty file tab is shown starts a notebook of its own;
// - a .ipynb with parts that are no cells opens with the cells it has, and one that cannot
//   be read leaves the notebook as it is;
// - Tab completes a name defined in the cell being written;
// - a number typed as `1e3` into a number box is given as the language writes it;
// - a cell that shows a set (a definition, an input) shows it, and only what follows from
//   the inputs waits for them;
// - what is typed into a row just added to a list replaces the value the row starts at;
// - the Docs pane's back leaves a search;
// - the marks of the selection follow the text when the notebook's width changes.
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
const texts = page => page.locator(".cell textarea").evaluateAll(ts => ts.map(t => t.value));
const tabNames = page => page.locator("#tabbar [role=tab]").allInnerTexts();
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "graph-web-"));

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 } });
const page = await ctx.newPage();
const errors = [];
page.on("pageerror", e => errors.push(e.message));
let answer = "my.graph";
page.on("dialog", d => d.accept(answer));
await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
const fresh = async () => {
  if (await page.locator("#runtime").getAttribute("aria-pressed") === "true") { await page.click("#runtime"); await settle(page, 300); }
  await page.click("#reset"); await settle(page, 600);
};
const first = () => page.locator(".cell textarea").first();

// ---- the Docs pane loads when its tab is brought forward
await page.locator("#work .dv-tab", { hasText: "Docs" }).click(); await settle(page, 2000);
check(await page.locator("#docsbody a[data-item]").count() > 0, `the Docs pane loads when its tab is clicked (${(await page.locator("#docsbody").innerText()).slice(0, 30).replace(/\n/g, " ")})`);
// back leaves a search
await page.locator("#docsbody .docside a[data-item]").first().click(); await settle(page, 700);
const item = await page.locator("#docsbody h1").innerText();
await page.locator("#docsbody .docside a[data-item]").nth(2).click(); await settle(page, 700);
await page.fill("#docsq", "sort"); await settle(page, 1500);
check(/Results/.test(await page.locator("#docsbody h2").first().innerText()), "the Docs search shows its results");
await page.click("#docsprev"); await settle(page, 800);
check((await page.inputValue("#docsq")) === "" && (await page.locator("#docsbody h1").innerText()) === item, "back leaves the search and shows the page before");
await page.locator("#work .dv-tab", { hasText: "Rust: Types" }).click();

// ---- Tab completes a name of the cell being written
await fresh();
await first().fill("price: Int32;\ntotal: pri"); await settle(page, 1000);
await first().click(); await page.keyboard.press("Control+End"); await page.keyboard.press("Tab"); await settle(page, 700);
check((await texts(page))[0] === "price: Int32;\ntotal: price", `Tab completes a name the cell being written defines (${JSON.stringify((await texts(page))[0])})`);
await page.keyboard.type(" + 1;"); await settle(page, 1200);

// ---- Runtime changes nothing of the program
await page.click("#runtime"); await settle(page, 900);
await first().click(); await page.keyboard.press("Shift+Enter"); await settle(page, 1000);
check((await page.locator(".cell").count()) === 1, "Runtime: Shift+Enter on the last cell adds no cell");
await first().click(); await page.keyboard.press("Tab"); await settle(page, 500);
check((await texts(page))[0] === "price: Int32;\ntotal: price + 1;", "Runtime: Tab completes nothing");
await page.locator(".cell").first().hover(); await page.locator('.cell [data-a="more"]').first().click(); await settle(page, 300);
check(await page.locator("#ctxmenu button", { hasText: "Move up" }).isDisabled() && await page.locator("#ctxmenu button", { hasText: "Insert a cell below" }).isDisabled(), "Runtime: a cell's menu moves and inserts nothing");
await page.keyboard.press("Escape");
// a number as a number box takes it
await page.locator('.row.inp[data-p="price"] input').fill("1e3"); await settle(page, 1500);
const hints = await page.locator(".hint .hn").evaluateAll(hs => hs.map(h => h.dataset.p + "=" + h.querySelector(".hv")?.textContent));
check(hints.includes("price=1000") && hints.includes("total=1001"), `a number typed as 1e3 is given as 1000 (${JSON.stringify(hints)}, ${JSON.stringify(await page.locator(".inwhy").allInnerTexts())})`);
await page.click("#runtime"); await settle(page, 400);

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
await page.locator(".cell textarea").nth(1).fill("b: 2;"); await settle(page, 1200);
await page.locator(".cell").nth(1).hover(); await page.locator(".cell").nth(1).locator('[data-a="more"]').click();
await page.locator("#ctxmenu button", { hasText: "Move up" }).click(); await settle(page, 1500);
await page.reload(); await page.waitForSelector(".cell textarea"); await settle(page, 800);
check(JSON.stringify(await texts(page)) === JSON.stringify(["b: 2;", "a: 1;"]), `a cell moved up is where it was put after a reload (${JSON.stringify(await texts(page))})`);

// ---- a pinned Rust tab takes no cell
await fresh();
await first().fill("scale: { x: Int32, by: Int32, out: x * by };\nexport scale;"); await settle(page, 1500);
await first().evaluate(t => { t.focus(); t.setSelectionRange(2, 2); });
await page.keyboard.press("Alt+r"); await settle(page, 2500);
await page.locator('.rustpane[data-kind="types"] [data-r="pin"]').click(); await settle(page, 600);
check((await page.locator(".rotab").count()) === 1 && !(await page.locator("#addcell").isVisible()), `a pinned Rust tab has no + (${await tabNames(page)})`);
await page.locator('#tabbar [data-a="close"]').click(); await settle(page, 500);

// ---- an example picked while an empty file tab is shown starts a notebook of its own
await fresh();
await first().fill("mine: 42;"); await settle(page, 900);
await page.locator(".tabadd").click(); await settle(page, 600);
check((await tabNames(page)).includes("my.graph"), "a file tab is added");
await page.selectOption("#examples", "hello"); await settle(page, 3000);
const after = await texts(page);
check(!after.some(t => t.includes("mine: 42")) && !(await tabNames(page)).includes("my.graph") && after.length > 3, `the example replaces the notebook and its files (${after.length} cells, tabs ${await tabNames(page)})`);

// ---- .ipynb files that are not quite notebooks
await fresh();
await first().fill("kept: 1;"); await settle(page, 900);
const odd = path.join(tmp, "odd.ipynb"), bad = path.join(tmp, "bad.ipynb");
fs.writeFileSync(bad, JSON.stringify({ nbformat: 4, cells: 3 }));
await page.setInputFiles("#ipynbfile", bad); await settle(page, 600);
check((await texts(page))[0] === "kept: 1;" && /not a Jupyter notebook/.test(await page.locator("#status").innerText()), "a file that is no notebook leaves the cells as they are, and says so");
fs.writeFileSync(odd, JSON.stringify({ nbformat: 4, cells: [{ cell_type: "code", source: "x: 1" }, null, 7, { cell_type: "weird" }, { cell_type: "markdown", source: ["# hi\n", "<img src=x onerror=alert(1)>"] }],
  metadata: { graph: { tabs: [null, { name: "../evil.graph", cells: ["a: 1;"] }, { name: "ok.graph" }, { name: "ok.graph", cells: "no list" }, { name: 3 }] } } }));
await page.setInputFiles("#ipynbfile", odd); await settle(page, 2000);
check(JSON.stringify((await texts(page)).slice(0, 1)) === JSON.stringify(["x: 1"]) && (await page.locator(".cell").count()) === 2, `a notebook with parts that are no cells opens with the cells it has (${JSON.stringify(await texts(page))})`);
check(JSON.stringify(await tabNames(page)) === JSON.stringify(["notebook", "prelude.graph", "ok.graph"]), `and with the file tabs that are files, each once (${await tabNames(page)})`);
check((await page.locator(".cell .mdview img").count()) === 0, "its Markdown is text, not HTML");
await page.locator("#tabbar [role=tab]", { hasText: "ok.graph" }).click(); await settle(page, 400);
check((await page.locator(".cell textarea").count()) === 1, "a file tab without cells has one to write in");

// ---- a cell that shows a set shows it; what follows from the inputs waits for them
answer = undefined;
await page.locator("#tabbar [role=tab]").first().click();
await page.selectOption("#examples", "inputs"); await settle(page, 3500);
const outs = () => page.locator(".cell:not(.mdcell)").evaluateAll(cs => cs.map(c => [c.querySelector("textarea").value.trim().split("\n").pop().slice(0, 12), (c.querySelector(".out").innerText || "").replace(/\s+/g, " ").trim()]));
const shows = (list, last, re) => list.some(([l, o]) => l.startsWith(last) && re.test(o));
for (const mode of ["while writing", "in Runtime"]) {
  const o = await outs();
  check(shows(o, "Item:", /^Item: \{ name: Str/) && shows(o, "items:", /^\[Item; <= 4\]$/), `${mode}: a definition and an input show their sets (${JSON.stringify(o.map(x => x[1].slice(0, 24)))})`);
  check(shows(o, "label:", /^waiting for its inputs/), `${mode}: a name that follows from the inputs waits for them`);
  if (mode === "while writing") { await page.click("#runtime"); await settle(page, 3000); }
}
await page.click("#runtime"); await settle(page, 400);

// ---- a row added to a list is written in at once
await fresh();
await first().fill("nums: [Int32; _];\nall: { nums, s: nums.sum };"); await settle(page, 1200);
await page.click("#runtime"); await settle(page, 1200);
await page.locator('.row.inp[data-p="nums"] .vadd').click(); await settle(page, 700);
await page.keyboard.type("12", { delay: 40 }); await settle(page, 900);
await page.locator('.row.inp[data-p="nums"] .vadd').click(); await settle(page, 700);
await page.keyboard.type("-5", { delay: 40 }); await settle(page, 1200);
const sum = await page.locator(".hint .hn").evaluateAll(hs => hs.map(h => h.dataset.p + "=" + h.querySelector(".hv")?.textContent));
check(sum.includes("nums=[12, -5]") && sum.includes("all.s=7"), `what is typed into a new row of a list takes the place of what the row starts at (${JSON.stringify(sum)})`);
await page.click("#runtime"); await settle(page, 400);

// ---- the marks of the selection follow the text when the width changes
await fresh();
await first().fill("price: 12; // the price of one thing, written with a long comment so that the line wraps when the notebook is narrow, and more words, and more words still\nqty: 3;\ntotal: price * qty;"); await settle(page, 1200);
await first().evaluate(t => { const i = t.value.lastIndexOf("price") + 2; t.focus(); t.setSelectionRange(i, i); });
await page.keyboard.press("Shift+F12"); await settle(page, 900);
const marks = () => page.evaluate(() => {
  const d = document.querySelector(".cell"), pre = d.querySelector("pre"), ed = d.querySelector(".ed").getBoundingClientRect(), v = d.querySelector("textarea").value;
  const at = i => { const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let k = 0, n; while ((n = w.nextNode())) { if (i < k + n.data.length) { const r = document.createRange(); r.setStart(n, i - k); r.setEnd(n, i - k + 5); const q = r.getBoundingClientRect(); return [Math.round(q.left - ed.left), Math.round(q.top - ed.top)]; } k += n.data.length; } };
  return { have: [...d.querySelectorAll(".occ")].map(m => [Math.round(parseFloat(m.style.left)), Math.round(parseFloat(m.style.top))]), want: [at(0), at(v.lastIndexOf("price"))] };
});
const m1 = await marks();
check(JSON.stringify(m1.have) === JSON.stringify(m1.want), `the uses of a name are marked where they are (${JSON.stringify(m1)})`);
await page.setViewportSize({ width: 950, height: 900 }); await settle(page, 900);
const m2 = await marks();
check(JSON.stringify(m2.have) === JSON.stringify(m2.want) && JSON.stringify(m2.want) !== JSON.stringify(m1.want), `and where they are after the notebook's width changed (${JSON.stringify(m2)})`);

check(errors.length === 0, `no error reached the page ${errors.length ? JSON.stringify(errors) : ""}`);
await browser.close();
fs.rmSync(tmp, { recursive: true, force: true });
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
