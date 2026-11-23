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
// - the Runtime play/pause sits left of the tabs, says on/off, makes the text read-only,
//   gives each input its editor at the end of its line, and narrows every hint in place;
//   it is the same editor: hover cards (on words and on values), the menu work in it;
// - a Markdown cell renders headings, lists, tables, quotes, links and code (as newlang),
//   takes no HTML, edits on double-click and renders again on Shift+Enter; its code
//   block's button puts the example into a new code cell;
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
  await page.waitForSelector(".cell textarea");
  page.on("dialog", d => d.accept());
  // a new notebook
  await page.click("#reset").catch(() => {});
  await settle(page);
  const ta = page.locator(".cell textarea").first();
  await ta.fill("// the starting value\nx: 3; // a comment\ny: x + 1");
  await settle(page); await settle(page);
  const rows = async () => (await page.locator(".cell").first().locator(".hint .hn").allTextContents()).map(t => t.replace(/\s+/g, " ").trim());
  const out = async () => ((await page.locator(".cell").first().locator(".out").textContent()) || "").trim();
  check((await rows()).length === 0, `${label}: while writing nothing is inline (what is decided by what is written is not runtime state) (${JSON.stringify(await rows())})`);
  check(/4$/.test(await out()), `${label}: the last line without \`;\` shows its value under the cell (${await out()})`);
  check(!(await ta.inputValue()).includes("⟶"), `${label}: the hints are not part of the text`);
  // M then Y, in command mode
  const cell = page.locator(".cell").first();
  await ta.press("Escape"); await cell.press("m"); await settle(page);
  check(await page.locator(".cell").first().evaluate(d => d.classList.contains("mdcell")), `${label}: M makes it Markdown`);
  check((await page.locator(".cell").first().locator(".hint:visible").count()) === 0, `${label}: a Markdown cell has no values`);
  await page.locator(".cell").first().focus(); await page.locator(".cell").first().press("y"); await settle(page); await settle(page);
  const c1 = page.locator(".cell").first();
  check(!(await c1.evaluate(d => d.classList.contains("mdcell"))), `${label}: Y makes it code again`);
  check((await c1.locator("textarea").count()) === 1 && (await c1.locator(".ed").isVisible()), `${label}: one editor`);
  check(!(await c1.locator(".mdview").isVisible()), `${label}: no Markdown view left on the code cell`);
  check((await c1.locator("textarea").inputValue()).includes("// a comment"), `${label}: the comments are kept`);
  check((await rows()).length === 0 && /4$/.test(await out()), `${label}: after M, Y the cell shows what it showed`);
  // the md/code button both ways
  await c1.locator('[data-a="type"]').click(); await settle(page);
  await page.locator(".cell").first().locator('[data-a="type"]').click(); await settle(page); await settle(page);
  check((await page.locator(".cell").first().locator(".ed:visible").count()) === 1, `${label}: the md/code button both ways keeps one editor`);
  // a `;` keeps it quiet
  await page.locator(".cell textarea").first().fill("x: 3;\ny: x + 1;");
  await settle(page); await settle(page);
  check((await out()) === "" && (await rows()).length === 0, `${label}: with \`;\` the cell shows nothing`);
  await page.locator(".cell textarea").first().fill("x: 3;\nx + 10");
  await settle(page); await settle(page);
  check(/13$/.test(await out()) && (await rows()).length === 0, `${label}: a bare expression's answer is the cell's output (${await out()})`);

  // Runtime: the play/pause left of the tabs
  const rt = page.locator("#runtime");
  const box = await rt.boundingBox(), tabs = await page.locator("#tabbar").boundingBox();
  check(box && box.width >= 34 && box.height >= 34, `${label}: the Runtime button is big (${box && box.width}px)`);
  check(box && tabs && box.x < tabs.x, `${label}: it is left of the tabs`);
  const wasOn = (await rt.getAttribute("aria-pressed")) === "true";
  if (wasOn) { await rt.click(); await settle(page); }
  check((await rt.getAttribute("aria-label")) === "Runtime: off", `${label}: it says Runtime: off`);
  await page.locator(".cell textarea").first().fill("n: Int32;\nm: n * 2;");
  await settle(page); await settle(page);
  check((await rows()).length === 0, `${label}: no inline values while writing`);
  await rt.click(); await settle(page); await settle(page);
  check((await rt.getAttribute("aria-label")) === "Runtime: on" && (await rt.getAttribute("aria-pressed")) === "true", `${label}: pressed, it says Runtime: on`);
  check(await page.locator(".cell textarea").first().evaluate(t => t.readOnly), `${label}: in Runtime the text is read-only`);
  check((await page.locator('.cell').first().locator('.pv .inslot[data-in="n"] input').count()) === 1, `${label}: in Runtime the input n has its editor in the Inputs box on top of its cell`);
  const nIn = page.locator('.pv .inslot[data-in="n"] input').first();
  await nIn.fill("21"); await nIn.press("Enter"); await settle(page); await settle(page);
  await page.waitForTimeout(2800);
  check(JSON.stringify(await rows()) === JSON.stringify([": is 21", ": is 42"]), `${label}: given n, n and m show their runtime state inline (${JSON.stringify(await rows())})`);
  // Runtime is the same editor: the text is there (read-only), and a word, a value and the
  // right-click menu answer as while writing
  const rta = page.locator(".cell textarea").first();
  check(await rta.isVisible(), `${label}: in Runtime the editor is the same (its text box is there)`);
  const wordAt = await page.evaluate(() => { const pre = document.querySelector(".cell .ed pre"); const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) { if (n.parentElement.closest(".hint")) continue; const i = n.data.indexOf("m"); if (i >= 0 && n.data.trim() === "m") { const rg = document.createRange(); rg.setStart(n, i); rg.setEnd(n, i + 1); const q = rg.getBoundingClientRect(); return { x:q.left + q.width / 2, y:q.top + q.height / 2 }; } } return null; });
  if (wordAt) {
    await page.mouse.move(wordAt.x, wordAt.y); await page.mouse.move(wordAt.x + 1, wordAt.y); await page.waitForTimeout(1800);
    check(await page.locator("#hovercard").isVisible(), `${label}: in Runtime hovering a word opens its card`);
    await page.mouse.move(wordAt.x + 1, wordAt.y + 400); await page.waitForTimeout(900);
    check(!(await page.locator("#hovercard").isVisible()), `${label}: and it goes when the pointer leaves`);
    await page.mouse.click(wordAt.x, wordAt.y, { button:"right" }); await page.waitForTimeout(1800);
    check((await page.locator("#ctxmenu button").allTextContents()).some(t => t.startsWith("Go to definition")), `${label}: in Runtime the right-click menu is there`);
    await page.keyboard.press("Escape");
  } else check(false, `${label}: found the word m`);
  const val = page.locator('.cell').first().locator('.hint .hn[data-p="m"] .hv');
  const vb = await val.boundingBox();
  await page.mouse.move(vb.x + 4, vb.y + vb.height / 2); await page.mouse.move(vb.x + 5, vb.y + vb.height / 2); await page.waitForTimeout(1200);
  check(await page.locator("#hovercard").isVisible() && (await page.locator("#hovercard").textContent()).includes("42"), `${label}: hovering a value opens its card`);
  await page.keyboard.press("Escape");
  await rt.click(); await settle(page);

  // Markdown: typography, safety, editing, code blocks as newlang with "to a cell"
  await page.locator(".cell").first().locator("textarea").fill("");
  await page.locator(".cell").first().locator("textarea").press("Escape");
  await page.locator(".cell").first().locator("textarea").press("Escape");
  await page.locator(".cell").first().press("m"); await settle(page);
  const md = page.locator(".cell").first();
  await md.press("Enter");
  await md.locator("textarea").fill("# Title\n\nSome *words* and `code`, a [link](https://example.com).\n\n- one\n- two\n\n1. first\n2. second\n\n> a quote\n\n| a | b |\n| - | -: |\n| 1 | 2 |\n\n<img src=x onerror=\"window.__pwned=1\"><script>window.__pwned=2</script>\n\n```\nanswer: 41 + 1;\n```\n");
  await md.locator("textarea").press("Shift+Enter"); await settle(page);
  const view = page.locator(".cell").first().locator(".mdview");
  check(await view.isVisible(), `${label}: Shift+Enter renders the Markdown`);
  for (const sel of ["h1", "ul li", "ol li", "blockquote", "table th", "a[href^='https://']", "code", "pre .k-def, pre .k-num, pre span"])
    check((await view.locator(sel).count()) > 0, `${label}: Markdown renders ${sel}`);
  check(!(await page.evaluate(() => window.__pwned)) && (await view.locator("img, script").count()) === 0, `${label}: no HTML is run`);
  const before = await page.locator(".cell").count();
  await view.locator(".mdcopy").first().click(); await settle(page);
  check((await page.locator(".cell").count()) === before + 1, `${label}: a code block goes into a new cell`);
  check((await page.locator(".cell textarea").evaluateAll(t => t.map(x => x.value))).some(v => v.trim() === "answer: 41 + 1;"), `${label}: with the example's text`);
  await page.locator(".cell").first().locator(".mdview").dblclick();
  check(await page.locator(".cell").first().locator("textarea").isVisible(), `${label}: double-click edits it`);
  await page.locator(".cell").first().locator("textarea").press("Shift+Enter"); await settle(page);

  // a card's own fields, and (toggled) all of them with where they come from
  await page.locator(".cell textarea").last().fill("Room: { w: Int32, h: Int32, area: w * h };\nkitchen: Room & { w: 3, h: 4 };"); await settle(page); await settle(page);
  const kat = await page.evaluate(() => { const pre = [...document.querySelectorAll(".cell .ed pre")].pop(); const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) { const i = n.data.indexOf("kitchen"); if (i >= 0) { const rg = document.createRange(); rg.setStart(n, i + 2); rg.setEnd(n, i + 3); const q = rg.getBoundingClientRect(); return { x:q.left + 1, y:q.top + q.height / 2 }; } } return null; });
  await page.mouse.move(kat.x, kat.y); await page.mouse.move(kat.x + 1, kat.y); await page.waitForTimeout(2200);
  const card = page.locator("#hovercard");
  if (await card.locator('button[data-f="own"][aria-pressed="false"]').count()) await card.locator('button[data-f="own"]').click();
  await page.waitForTimeout(200);
  check((await card.textContent()).includes("area") && !(await card.textContent()).includes("provided by the compiler"), `${label}: a card shows its own fields`);
  await card.locator('button[data-f="all"]').click(); await page.waitForTimeout(300);
  const ct = await card.textContent();
  check(ct.includes("from Room") && ct.includes("provided by the compiler"), `${label}: all fields, each with where it comes from`);
  await card.locator('button[data-f="own"]').click();
  await page.keyboard.press("Escape");

  // the prelude is a read-only tab after the notebook; a library name's definition is there
  check(JSON.stringify((await page.locator("#tabbar .tab").allTextContents()).slice(0, 2)) === JSON.stringify(["notebook", "prelude.graph"]), `${label}: prelude.graph is the first tab after the notebook`);
  const pta = page.locator(".cell textarea").last();
  await pta.fill("[3, 1, 2].sorted"); await settle(page);
  await pta.focus(); await page.evaluate(() => { const t = [...document.querySelectorAll(".cell textarea")].pop(); const i = t.value.indexOf("sorted") + 2; t.setSelectionRange(i, i); });
  await pta.press("F12"); await page.waitForTimeout(2500);
  check(await page.locator('#tabbar .tab[aria-selected="true"]').textContent() === "prelude.graph", `${label}: F12 on sorted opens prelude.graph`);
  check(await page.locator(".cell textarea").first().evaluate(t => t.readOnly && t.value.includes("sorted:")), `${label}: there, read-only, with its source`);
  check((await page.locator("#tabbar .tabtools").count()) === 0, `${label}: it cannot be renamed or closed`);
  await page.locator('#tabbar .tab[data-t="-1"]').click(); await page.waitForTimeout(300);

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
