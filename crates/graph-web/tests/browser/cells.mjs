// A scripted browser scenario of the notebook's cells (headless Chromium, playwright-core).
// Not a cargo test: it needs a browser. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/cells.mjs http://127.0.0.1:8799
//
// It checks that
// - each statement's value is inline at the end of its line (a decoration, not text), and a
//   bare expression's answer too; nothing is under a cell but errors and rich outputs;
// - a code cell made Markdown (M) and code again (Y), or by the md/code button, keeps one
//   editor and its comments, and shows what it showed before;
// - there is no Runtime button: the cells are always written in, the inputs always given,
//   gives each input its editor at the end of its line, and narrows every hint in place;
//   it is the same editor: hover cards (on words and on values, levels), the menu work in it;
// - a list's editor: an empty row last that typing makes a member, Enter to the next row,
//   Backspace in an empty row takes it out, Alt+↑/↓ moves one, × removes one, the limit
//   shown quietly and the empty row shut at it, lines pasted are members, a list of structs
//   is a table, a list of tags is chips; a member outside its set is not taken; an input's
//   name, its set under it, and its control right beside it;
// - a Markdown cell renders headings, lists, tables, quotes, links and code (as newlang),
//   takes no HTML, edits on double-click and renders again on Shift+Enter; its code
//   block's button puts the example into a new code cell;
// - the editor: Tab and Shift+Tab indent and unindent (a selection of lines too), Enter keeps
//   the indentation and adds a level after `{`, a closing bracket alone goes back a level,
//   Esc leaves the text; a cell's Format lays it out (its value unchanged; one Ctrl+Z takes it
//   back; a cell that does not read is left with a short note);
// - the page fits a phone's width.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const pageUrl = process.argv[3] ? base + process.argv[3] : base + "/";

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const settle = page => page.waitForTimeout(900);

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1280, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.goto(pageUrl);
  await page.waitForSelector(".cell .cm-content");
  page.on("dialog", d => d.accept());
  // a new notebook
  await page.click("#reset").catch(() => {});
  await settle(page);
  const ta = page.locator(".cell .cm-content").first();
  await ta.fill("// the starting value\nx: 3; // a comment\ny: x + 1");
  await settle(page); await settle(page);
  const rows = async () => (await page.locator(".cell").first().locator(".hint .hn").allTextContents()).map(t => t.replace(/\s+/g, " ").trim());
  const out = async () => ((await page.locator(".cell").first().locator(".out").textContent()) || "").trim();
  check((await rows()).length === 0, `${label}: while writing nothing is inline (what is decided by what is written is not runtime state) (${JSON.stringify(await rows())})`);
  check(/4$/.test(await out()), `${label}: the last line without \`;\` shows its value under the cell (${await out()})`);
  check(!(await ta.evaluate(t => t.value)).includes("⟶"), `${label}: the hints are not part of the text`);
  // M then Y, in command mode
  const cell = page.locator(".cell").first();
  await ta.press("Escape"); await cell.press("m"); await settle(page);
  check(await page.locator(".cell").first().evaluate(d => d.classList.contains("mdcell")), `${label}: M makes it Markdown`);
  check((await page.locator(".cell").first().locator(".hint:visible").count()) === 0, `${label}: a Markdown cell has no values`);
  await page.locator(".cell").first().focus(); await page.locator(".cell").first().press("y"); await settle(page); await settle(page);
  const c1 = page.locator(".cell").first();
  check(!(await c1.evaluate(d => d.classList.contains("mdcell"))), `${label}: Y makes it code again`);
  check((await c1.locator(".cm-content").count()) === 1 && (await c1.locator(".ed").isVisible()), `${label}: one editor`);
  check(!(await c1.locator(".mdview").isVisible()), `${label}: no Markdown view left on the code cell`);
  check((await c1.locator(".cm-content").evaluate(t => t.value)).includes("// a comment"), `${label}: the comments are kept`);
  check((await rows()).length === 0 && /4$/.test(await out()), `${label}: after M, Y the cell shows what it showed`);
  // the md/code button both ways
  await c1.locator('[data-a="type"]').click(); await settle(page);
  await page.locator(".cell").first().locator('[data-a="type"]').click(); await settle(page); await settle(page);
  check((await page.locator(".cell").first().locator(".ed:visible").count()) === 1, `${label}: the md/code button both ways keeps one editor`);
  // a `;` keeps it quiet
  await page.locator(".cell .cm-content").first().fill("x: 3;\ny: x + 1;");
  await settle(page); await settle(page);
  check((await out()) === "" && (await rows()).length === 0, `${label}: with \`;\` the cell shows nothing`);
  await page.locator(".cell .cm-content").first().fill("x: 3;\nx + 10");
  await settle(page); await settle(page);
  check(/13$/.test(await out()) && (await rows()).length === 0, `${label}: a bare expression's answer is the cell's output (${await out()})`);

  // always live: no running and paused; the cells are written in while the inputs are given
  check((await page.locator("#runtime").count()) === 0, `${label}: there is no Runtime button`);
  await page.locator(".cell .cm-content").first().fill("n: Int32;\nm: n * 2;");
  await settle(page); await settle(page); await page.waitForTimeout(2500);
  check(!(await page.locator(".cell .cm-content").first().evaluate(t => t.readOnly)), `${label}: the text is never read-only`);
  check((await page.locator('#cells .inslot[data-in="n"] input').count()) === 1, `${label}: the input n has its control at the cell that declares it`);
  const nIn = page.locator('#cells .inslot[data-in="n"] input').first();
  await nIn.fill("21"); await nIn.press("Enter"); await settle(page); await settle(page);
  await page.waitForTimeout(2800);
  check(JSON.stringify(await rows()) === JSON.stringify([": is 21", ": is 42"]), `${label}: given n, n and m show their runtime state inline (${JSON.stringify(await rows())})`);
  // Runtime is the same editor: the text is there (read-only), and a word, a value and the
  // right-click menu answer as while writing
  const rta = page.locator(".cell .cm-content").first();
  check(await rta.isVisible(), `${label}: the editor is there with the values shown`);
  await page.locator(".cell").first().scrollIntoViewIfNeeded();
  const wordAt = await page.evaluate(() => { const pre = document.querySelector(".cell .ed .cm-content"); const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) { if (n.parentElement.closest(".hint")) continue; const i = n.data.indexOf("m"); if (i >= 0 && n.data.trim() === "m") { const rg = document.createRange(); rg.setStart(n, i); rg.setEnd(n, i + 1); const q = rg.getBoundingClientRect(); return { x:q.left + q.width / 2, y:q.top + q.height / 2 }; } } return null; });
  if (wordAt) {
    await page.mouse.move(wordAt.x, wordAt.y); await page.mouse.move(wordAt.x + 1, wordAt.y); await page.waitForTimeout(1800);
    check(await page.locator("#hovercard").isVisible(), `${label}: hovering a word opens its card`);
    await page.mouse.move(wordAt.x + 1, wordAt.y + 400); await page.waitForTimeout(900);
    check(!(await page.locator("#hovercard").isVisible()), `${label}: and it goes when the pointer leaves`);
    await page.mouse.click(wordAt.x, wordAt.y, { button:"right" }); await page.waitForTimeout(1800);
    check((await page.locator("#ctxmenu button").allTextContents()).some(t => t.startsWith("Go to definition")), `${label}: the right-click menu is there`);
    await page.keyboard.press("Escape");
  } else check(false, `${label}: found the word m`);
  const val = page.locator('.cell').first().locator('.hint .hn[data-p="m"] .hv');
  await val.scrollIntoViewIfNeeded();
  const vb = await val.boundingBox();
  await page.mouse.move(vb.x + 4, vb.y + vb.height / 2); await page.mouse.move(vb.x + 5, vb.y + vb.height / 2); await page.waitForTimeout(1200);
  check(await page.locator("#hovercard").isVisible() && (await page.locator("#hovercard").textContent()).includes("42"), `${label}: hovering a value opens its card`);
  await page.keyboard.press("Escape");

  // ---- the list editor: an empty row last to type into, Enter, Backspace, Alt+↑/↓, the
  // limit, paste, a table for a list of structs, chips for a list of a few choices
  await page.locator(".cell .cm-content").first().fill("Small: id;\nLarge: id;\nnums: [Int32; <= 4];\nwords: [Str; _];\nitems: [{ name: Str, qty: Int32: >= 1 }; <= 3];\nsizes: [Small | Large; <= 3];\nf\"{nums.len} {words.len} {items.len} {sizes.len}\"");
  await settle(page); await settle(page); await page.waitForTimeout(1500);
  const lrow = p => page.locator(`#cells .row.inp[data-p="${p}"]`);
  const members = p => lrow(p).locator(".vrow:not(.vnew)");
  const newRow = p => lrow(p).locator(".vrow.vnew");
  const values = p => members(p).locator(":is(input, textarea).v").evaluateAll(xs => xs.map(x => x.value));
  // (the value the store took, as the browser keeps it)
  const taken = p => page.evaluate(p => JSON.stringify(JSON.parse(localStorage.getItem("graph.flow.inputs") || "{}")[p]?.value ?? null), p);
  const until = async (f, ms = 8000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(150); } return false; };
  check(await members("nums").count() === 0 && await newRow("nums").count() === 1 && await lrow("nums").locator(".vadd").count() === 0, `${label}: an empty list is one empty row to type into, no "+ member" button`);
  check(/0 \/ 4/.test(await lrow("nums").locator(".vcount").innerText()), `${label}: the limit is shown quietly (${await lrow("nums").locator(".vcount").innerText()})`);
  await newRow("nums").locator("input").click(); await page.keyboard.type("5");
  check(await until(async () => await members("nums").count() === 1 && await newRow("nums").count() === 1), `${label}: typing in the empty row makes a member, and a new empty row is there`);
  check(await page.evaluate(() => document.activeElement?.closest(".vrow")?.dataset.k) === "0", `${label}: the box being typed in keeps the focus`);
  await page.keyboard.press("Enter");
  check(await page.evaluate(() => !!document.activeElement?.closest(".vrow.vnew")), `${label}: Enter in the last member goes to the empty row`);
  await page.keyboard.type("7"); await page.keyboard.press("Enter"); await page.keyboard.type("9");
  check(await until(async () => JSON.stringify(await values("nums")) === '["5","7","9"]'), `${label}: Enter, then typing, makes the next (${await values("nums")})`);
  check(await until(async () => await taken("nums") === "[5,7,9]", 6000), `${label}: they are taken (${await taken("nums")})`);
  // Backspace in an empty row takes it out
  const second = members("nums").nth(1).locator("input");
  await second.fill(""); await second.press("Backspace");
  check(await until(async () => JSON.stringify(await values("nums")) === '["5","9"]'), `${label}: Backspace in an empty row takes it out (${await values("nums")})`);
  check(await page.evaluate(() => document.activeElement?.closest(".vrow")?.dataset.k) === "0", `${label}: and the row before has the focus`);
  // Alt+↓ moves a member down, Alt+↑ up
  await page.keyboard.press("Alt+ArrowDown");
  check(await until(async () => JSON.stringify(await values("nums")) === '["9","5"]'), `${label}: Alt+↓ moves a member down (${await values("nums")})`);
  check(await page.evaluate(() => document.activeElement?.value) === "5", `${label}: keeping the focus in it`);
  check(await until(async () => await taken("nums") === "[9,5]", 6000), `${label}: the new order is taken (${await taken("nums")})`);
  await page.keyboard.press("Alt+ArrowUp");
  check(await until(async () => JSON.stringify(await values("nums")) === '["5","9"]'), `${label}: Alt+↑ moves it back up`);
  // × takes one out
  await members("nums").nth(0).locator('button[aria-label="remove member 0"]').click();
  check(await until(async () => JSON.stringify(await values("nums")) === '["9"]'), `${label}: × takes a member out`);
  // a member outside the set is not taken
  await newRow("nums").locator("input").click(); await page.keyboard.type("99999999999"); await page.waitForTimeout(500);
  check(/at most 2147483647/.test(await lrow("nums").locator(".inmeta").innerText()) && await taken("nums") === "[9]", `${label}: a member outside its set is not taken (${await lrow("nums").locator(".inmeta").innerText()}; ${await taken("nums")})`);
  await members("nums").nth(1).locator("input").fill("2");
  await newRow("nums").locator("input").click(); await page.keyboard.type("3");
  await newRow("nums").locator("input").click(); await page.keyboard.type("4");
  check(await until(async () => await members("nums").count() === 4 && /4 \/ 4/.test(await lrow("nums").locator(".vcount").innerText())), `${label}: up to the limit (${await lrow("nums").locator(".vcount").innerText()})`);
  check(await newRow("nums").locator("input").isDisabled() && await newRow("nums").evaluate(r => r.classList.contains("vfull")), `${label}: at the limit the empty row is shut`);
  // paste several lines into a list of texts: a member each
  await newRow("words").locator("input").focus();
  await newRow("words").locator("input").evaluate(i => { const d = new DataTransfer(); d.setData("text/plain", "alpha\nbeta\n\ngamma\n"); i.dispatchEvent(new ClipboardEvent("paste", { clipboardData:d, bubbles:true, cancelable:true })); });
  check(await until(async () => JSON.stringify(await values("words")) === '["alpha","beta","gamma"]'), `${label}: lines pasted are members, one a line (${await values("words")})`);
  check(await until(async () => await taken("words") === '["alpha","beta","gamma"]', 6000), `${label}: taken (${await taken("words")})`);
  // a list of structs of boxes is a table: a column a field
  check(await lrow("items").locator(".vlist.vtable").count() === 1 && JSON.stringify(await lrow("items").locator(".vthead .k-fld").allInnerTexts()) === '["name","qty"]', `${label}: a list of structs is a table, a column a field`);
  await newRow("items").locator('.vfield[data-f="name"] input').click(); await page.keyboard.type("pen");
  check(await until(async () => await members("items").count() === 1), `${label}: typing in the table's empty row makes a row`);
  await members("items").nth(0).locator('.vfield[data-f="qty"] input').fill("3"); await members("items").nth(0).locator('.vfield[data-f="qty"] input').press("Enter");
  check(await until(async () => await taken("items") === '[{"name":"pen","qty":3}]', 6000), `${label}: its fields are given (${await taken("items")})`);
  const cols = await members("items").nth(0).evaluate(r => [...r.querySelectorAll(".vfield")].map(f => Math.round(f.getBoundingClientRect().top)));
  check(cols.length === 2 && cols[0] === cols[1], `${label}: the fields of a row are side by side (${cols})`);
  // a list of a few choices is chips
  check(await lrow("sizes").locator(".vchips").count() === 1, `${label}: a list of tags is chips`);
  await lrow("sizes").locator('button[aria-label="add Large"]').click(); await lrow("sizes").locator('button[aria-label="add Small"]').click();
  check(await until(async () => JSON.stringify(await lrow("sizes").locator(".vchip.vmember").evaluateAll(cs => cs.map(c => c.childNodes[1].textContent))) === '["Large","Small"]'), `${label}: a chip for each choice adds it`);
  check(await until(async () => await taken("sizes") === '["Large","Small"]', 6000), `${label}: taken (${await taken("sizes")})`);
  await lrow("sizes").locator(".vchip.vmember").first().focus(); await page.keyboard.press("Alt+ArrowRight");
  check(await until(async () => await taken("sizes") === '["Small","Large"]', 6000), `${label}: Alt+→ moves a chip (${await taken("sizes")})`);
  await lrow("sizes").locator('button[aria-label="add Large"]').click();
  check(await until(async () => await lrow("sizes").locator('button[aria-label="add Large"]').isDisabled()), `${label}: at the limit the choices are shut`);
  // the name, its set under it, and the control right beside it
  // (beside it where there is room; on a phone, right under it)
  const near = await lrow("words").evaluate(r => { const n = r.querySelector(".inlab .k-def").getBoundingClientRect(), c = r.querySelector(".inslot").getBoundingClientRect(); return c.top < n.bottom ? Math.round(c.left - n.right) : Math.round(Math.abs(c.left - n.left) + (c.top - n.bottom)); });
  check(near >= 0 && near < 120, `${label}: an input's control is right beside its name, or under it (${near}px)`);
  check(/\[Str; _\]/.test(await lrow("words").locator(".inlab .inset").innerText()), `${label}: the set is under the name`);

  // Markdown: typography, safety, editing, code blocks as newlang with "to a cell"
  await page.locator(".cell").first().locator(".cm-content").fill("");
  await page.locator(".cell").first().locator(".cm-content").press("Escape");
  await page.locator(".cell").first().locator(".cm-content").press("Escape");
  await page.locator(".cell").first().press("m"); await settle(page);
  const md = page.locator(".cell").first();
  await md.press("Enter");
  await md.locator(".cm-content").fill("# Title\n\nSome *words* and `code`, a [link](https://example.com).\n\n- one\n- two\n\n1. first\n2. second\n\n> a quote\n\n| a | b |\n| - | -: |\n| 1 | 2 |\n\n<img src=x onerror=\"window.__pwned=1\"><script>window.__pwned=2</script>\n\n```\nanswer: 41 + 1;\n```\n");
  await md.locator(".cm-content").press("Shift+Enter"); await settle(page);
  const view = page.locator(".cell").first().locator(".mdview");
  check(await view.isVisible(), `${label}: Shift+Enter renders the Markdown`);
  for (const sel of ["h1", "ul li", "ol li", "blockquote", "table th", "a[href^='https://']", "code", "pre .k-def, pre .k-num, pre span"])
    check((await view.locator(sel).count()) > 0, `${label}: Markdown renders ${sel}`);
  check(!(await page.evaluate(() => window.__pwned)) && (await view.locator("img, script").count()) === 0, `${label}: no HTML is run`);
  await page.locator(".cell").first().locator(".mdview").dblclick();
  check(await page.locator(".cell").first().locator(".cm-content").isVisible(), `${label}: double-click edits it`);
  await page.locator(".cell").first().locator(".cm-content").press("Shift+Enter"); await settle(page);

  // a card's own fields, and (toggled) all of them with where they come from
  await page.locator(".cell .cm-content").last().fill("Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };"); await settle(page); await settle(page);
  const kat = await page.evaluate(() => { const pre = [...document.querySelectorAll(".cell .ed .cm-content")].pop(); const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) { const i = n.data.indexOf("kitchen"); if (i >= 0) { const rg = document.createRange(); rg.setStart(n, i + 2); rg.setEnd(n, i + 3); const q = rg.getBoundingClientRect(); return { x:q.left + 1, y:q.top + q.height / 2 }; } } return null; });
  await page.mouse.move(kat.x, kat.y); await page.mouse.move(kat.x + 1, kat.y); await page.waitForTimeout(2200);
  const card = page.locator("#hovercard");
  await page.waitForTimeout(400);
  const ct = await card.textContent();
  check(ct.includes("area") && ct.includes("w * h") && /Room, cell \d/.test(ct), `${label}: a card shows the computed field with its formula and where it is written (${ct.slice(0, 160)})`);
  check(!ct.includes("provided by the compiler"), `${label}: the card guesses no field's origin`);
  await card.locator('[data-level="1"]').click(); await page.waitForTimeout(900);
  check(!(await card.locator(".hc-body").textContent()).includes("area"), `${label}: level 1 shows only what was given`);
  await card.locator('[data-level="2"]').click(); await page.waitForTimeout(900);
  check((await card.locator(".hc-body").textContent()).includes("area"), `${label}: level 2 adds the computed field`);
  await page.keyboard.press("Escape");
  // the prelude is a read-only tab after the notebook; a library name's definition is there
  check(JSON.stringify((await page.locator("#tabbar .tab").allTextContents()).slice(0, 2)) === JSON.stringify(["notebook", "prelude.graph"]), `${label}: prelude.graph is the first tab after the notebook`);
  const pta = page.locator(".cell .cm-content").last();
  await pta.fill("[3, 1, 2].sorted"); await settle(page);
  await pta.focus(); await page.evaluate(() => { const t = [...document.querySelectorAll(".cell .cm-content")].pop(); const i = t.value.indexOf("sorted") + 2; t.setSelectionRange(i, i); });
  await pta.press("F12"); await page.waitForTimeout(2500);
  check(await page.locator('#tabbar .tab[aria-selected="true"]').textContent() === "prelude.graph", `${label}: F12 on sorted opens prelude.graph`);
  check(await page.locator(".cell .cm-content").first().evaluate(t => t.readOnly && t.value.includes("sorted:")), `${label}: there, read-only, with its source`);
  check((await page.locator("#tabbar .tab[aria-selected=\"true\"] .tclose").count()) === 0, `${label}: it cannot be renamed or closed`);
  await page.locator('#tabbar .tab[data-t="-1"]').click(); await page.waitForTimeout(300);

  // ---- the editor: Tab and Shift+Tab indent and unindent, Enter keeps the indentation and
  // adds a level after an opening bracket, Format lays a cell out (one Ctrl+Z takes it back)
  const ed = page.locator(".cell .cm-content").last();
  const edVal = () => ed.evaluate(t => t.value);
  const setText = (text, caret) => ed.evaluate((t, [x, c]) => { t.edit(0, t.value.length, x, c ?? x.length, "input.type"); t.focus(); }, [text, caret]);
  await setText("");
  await page.keyboard.press("Tab");
  check(await edVal() === "    ", `${label}: Tab on an empty line writes four spaces (${JSON.stringify(await edVal())})`);
  await setText("a: 1;\nb: 2;"); await ed.evaluate(t => t.setSelectionRange(0, t.value.length));
  await page.keyboard.press("Tab");
  check(await edVal() === "    a: 1;\n    b: 2;", `${label}: Tab with two lines selected indents both (${JSON.stringify(await edVal())})`);
  check(await ed.evaluate(t => t.selectionStart <= 4 && t.selectionEnd === t.value.length), `${label}: and keeps them selected (${await ed.evaluate(t => [t.selectionStart, t.selectionEnd])})`);
  await page.keyboard.press("Shift+Tab");
  check(await edVal() === "a: 1;\nb: 2;", `${label}: Shift+Tab unindents both (${JSON.stringify(await edVal())})`);
  await setText("p: {\n    x: 1,");
  await page.keyboard.press("Enter");
  check(await edVal() === "p: {\n    x: 1,\n    ", `${label}: Enter after a line indented 4 keeps 4 (${JSON.stringify(await edVal())})`);
  await setText("p: {\n    q: {");
  await page.keyboard.press("Enter");
  check(await edVal() === "p: {\n    q: {\n        ", `${label}: Enter after \`{\` gives 8 (${JSON.stringify(await edVal())})`);
  await page.keyboard.type("x: 1,"); await page.keyboard.press("Enter"); await page.keyboard.type("}");
  check(await edVal() === "p: {\n    q: {\n        x: 1,\n    }", `${label}: a closing bracket typed on its own line goes back a level (${JSON.stringify(await edVal())})`);
  await page.keyboard.press("Escape");
  check(await page.locator(".cell").last().evaluate(d => d === document.activeElement), `${label}: Esc leaves the text for the cell`);
  // Format: a cell laid out badly, laid out by the formatter; its value stays
  const fcell = page.locator(".cell").last();
  await setText("kitchen:{w:3,\n  h:4}"); await settle(page); await settle(page);
  const fout = async () => ((await fcell.locator(".out").textContent()) || "").replace(/\s+/g, " ").trim();
  const valueBefore = await fout();
  await fcell.locator(".fmtbtn").click();
  await page.waitForFunction(() => [...document.querySelectorAll(".cell .cm-content")].pop().value !== "kitchen:{w:3,\n  h:4}", null, { timeout:5000 }).catch(() => {});
  check(await edVal() === "kitchen: { w: 3, h: 4 }", `${label}: Format lays the cell out (${JSON.stringify(await edVal())})`);
  await settle(page); await settle(page);
  check(valueBefore.includes("3") && await fout() === valueBefore, `${label}: and its value is unchanged (${valueBefore} / ${await fout()})`);
  await ed.focus(); await page.keyboard.press("Control+z");
  check(await edVal() === "kitchen:{w:3,\n  h:4}", `${label}: one Ctrl+Z takes the Format back (${JSON.stringify(await edVal())})`);
  await setText("x: {"); await settle(page);
  await fcell.locator(".fmtbtn").click(); await page.waitForTimeout(800);
  check(await edVal() === "x: {" && /not formatted/.test(await fcell.locator(".fmtbtn").getAttribute("data-note") || ""), `${label}: a cell that does not read is left as it is, with a short note`);
  await setText(""); await settle(page);

  // the page fits the width
  const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  check(over <= 1, `${label}: no sideways scroll (${over}px)`);
  check(errors.length === 0, `${label}: no script errors ${JSON.stringify(errors)}`);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/cells-${label}.png`, fullPage: false });
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
