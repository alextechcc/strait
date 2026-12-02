// A scripted browser scenario of the notebook's files (headless Chromium, playwright-core).
// Not a cargo test: it needs a browser, and a server whose notebooks folder is an empty
// folder of the test's own (never ~/notebooks):
//
//   d=$(mktemp -d); graph-web --notebooks "$d" 127.0.0.1:8799 &
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/files.mjs http://127.0.0.1:8799 "$d"
//
// It checks, at desktop and phone width, that
// - a new notebook is untitled; an edit marks it (• in the toolbar and the tab's title);
// - Ctrl+S on a notebook with no file asks for a name in the page, saves it to the folder,
//   names the file in the toolbar (without `.notebook`) and the title, and clears the mark; Ctrl+S again saves
//   with no question;
// - a file changed on disk since it was opened is not overwritten: the page asks, and
//   Overwrite writes it;
// - Open… lists the folder's notebooks and opens one as the cells; New makes an untitled one;
// - a reload keeps the file's name; leaving with unsaved changes asks first;
// - `?open=name.notebook` and `#open=name.notebook` open a notebook by its link;
// - the file's controls fit a phone's width.
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const dir = process.argv[3];
if (!dir || !fs.existsSync(dir)) { console.error("give the server's notebooks folder (an empty folder of the test's own)"); process.exit(2); }

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const settle = (page, ms = 900) => page.waitForTimeout(ms);
const MOD = process.platform === "darwin" ? "Meta" : "Control";

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1280, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport, hasTouch: label === "phone" });
  const page = await ctx.newPage();
  const errors = [], dialogs = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => { dialogs.push(d.type()); d.accept(); });
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content"); await settle(page);
  await page.click("#reset"); await settle(page);
  const name = `trip-${label}`, file = path.join(dir, name + ".notebook");
  const fname = () => page.locator("#fname").textContent();
  const dirty = () => page.locator("#fdirty").isVisible();
  check((await fname()) === "untitled" && !(await dirty()), `${label}: a new notebook is untitled, with no mark`);

  await page.locator(".cell .cm-content").first().fill("legs: [3, 4];\nlegs.sum");
  await settle(page);
  check(await dirty(), `${label}: an edit marks the notebook`);
  check((await page.title()).startsWith("• untitled"), `${label}: and the tab's title (${await page.title()})`);

  // Ctrl+S with no file: a name asked in the page
  await page.keyboard.press(`${MOD}+s`); await settle(page, 300);
  check(await page.locator("#filedlg").isVisible(), `${label}: Ctrl+S asks for a name in the page`);
  check(await page.locator("#fdname").evaluate(i => document.activeElement === i), `${label}: the name is focused`);
  await page.locator("#fdname").fill(name); await page.locator("#fdname").press("Enter"); await settle(page);
  check(!(await page.locator("#filedlg").isVisible()), `${label}: Enter saves and closes it`);
  check(fs.existsSync(file) && fs.readFileSync(file, "utf8") === "legs: [3, 4];\nlegs.sum\n", `${label}: the file is in the folder, as the notebook writes it`);
  check((await fname()) === name && !(await dirty()), `${label}: the toolbar names the file, with no mark (${await fname()})`);
  check((await page.title()).startsWith(name + " "), `${label}: so does the title (${await page.title()})`);

  // Ctrl+S again, from inside a cell: no question
  await page.locator(".cell .cm-content").first().fill("legs: [3, 4, 5];\nlegs.sum");
  await settle(page);
  check(await dirty(), `${label}: marked again`);
  await page.locator(".cell .cm-content").first().press(`${MOD}+s`); await settle(page);
  check(!(await page.locator("#filedlg").isVisible()) && !(await dirty()), `${label}: Ctrl+S in a cell saves with no question`);
  check(fs.readFileSync(file, "utf8").includes("[3, 4, 5]"), `${label}: and the file has the change`);
  check(!dialogs.length, `${label}: no browser dialog (no save-page, no prompt) (${dialogs})`);

  // changed on disk: asked, then overwritten
  await page.waitForTimeout(20);
  fs.writeFileSync(file, "other: 1\n");
  await page.locator(".cell .cm-content").first().fill("legs: [1];\nlegs.sum");
  await settle(page);
  await page.click("#fsave"); await settle(page, 400);
  check(await page.locator("#filedlg").isVisible() && /changed on disk/i.test(await page.locator("#filedlg").textContent()), `${label}: a file changed on disk is asked about`);
  check(fs.readFileSync(file, "utf8") === "other: 1\n", `${label}: and left as it is meanwhile`);
  await page.locator("#fdbtns button", { hasText: "Overwrite" }).click(); await settle(page);
  check(fs.readFileSync(file, "utf8").includes("legs: [1]") && !(await dirty()), `${label}: Overwrite writes it`);

  // New, then Open… the file
  await page.click("#reset"); await settle(page);
  check((await fname()) === "untitled", `${label}: New is untitled`);
  await page.click("#fopen"); await settle(page, 400);
  const listed = await page.locator("#fdlist button .fdn").allTextContents();
  check(listed.includes(name + ".notebook"), `${label}: Open… lists the folder (${listed})`);
  check(!(await page.locator("#fdname").isVisible()), `${label}: with a few, no box to type in`);
  await page.locator("#fdlist button", { hasText: name }).click(); await settle(page); await settle(page);
  const texts = await page.locator(".cell .cm-content").evaluateAll(ts => ts.map(t => t.value));
  check(texts.length === 1 && texts[0] === "legs: [1];\nlegs.sum", `${label}: it opens as the cells (${JSON.stringify(texts)})`);
  check((await fname()) === name && !(await dirty()), `${label}: named, unmarked`);

  // a reload keeps the name; leaving with changes asks first
  await page.reload(); await page.waitForSelector(".cell .cm-content"); await settle(page);
  check((await fname()) === name && !(await dirty()), `${label}: a reload keeps the file (${await fname()})`);
  await page.locator(".cell .cm-content").first().fill("legs: [2];\nlegs.sum"); await settle(page);
  dialogs.length = 0;
  await page.reload(); await page.waitForSelector(".cell .cm-content"); await settle(page);
  check(dialogs.includes("beforeunload"), `${label}: leaving with unsaved changes asks first (${dialogs})`);

  // a link opens a notebook
  fs.writeFileSync(path.join(dir, "linked.notebook"), "//! # Linked\n\nanswer: 42\n");
  const p2 = await ctx.newPage();
  p2.on("pageerror", e => errors.push(e.message));
  p2.on("dialog", d => d.accept());
  await p2.goto(base + "/?open=linked.notebook"); await p2.waitForSelector(".cell .cm-content"); await settle(p2); await settle(p2);
  const t2 = await p2.locator(".cell .cm-content").evaluateAll(ts => ts.map(t => t.value));
  check(t2.includes("answer: 42") && (await p2.locator("#fname").textContent()) === "linked", `${label}: ?open= opens it (${JSON.stringify(t2)})`);
  check(!new URL(p2.url()).search.includes("open="), `${label}: and is taken out of the address`);
  await p2.click("#reset"); await settle(p2);
  await p2.evaluate(() => { location.hash = "#open=linked.notebook"; });
  await settle(p2); await settle(p2);
  check((await p2.locator("#fname").textContent()) === "linked", `${label}: so does #open=`);
  await p2.close();

  // the controls fit
  const fit = await page.evaluate(() => {
    const ids = ["fname", "fopen", "fsave", "fsaveas", "reset"];
    return { over: document.documentElement.scrollWidth - innerWidth, out: ids.filter(id => { const r = document.getElementById(id).getBoundingClientRect(); return r.right > innerWidth || r.width === 0; }) };
  });
  check(fit.over <= 0 && !fit.out.length, `${label}: the file's controls fit the width (${JSON.stringify(fit)})`);
  check(!errors.length, `${label}: no errors on the page (${errors.slice(0, 3).join(" | ")})`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
