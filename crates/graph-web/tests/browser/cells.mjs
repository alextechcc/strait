// A scripted browser scenario of the notebook's cells (headless Chromium, playwright-core).
// Not a cargo test: it needs a browser. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/cells.mjs http://127.0.0.1:8799
//
// It checks that
// - a code cell made Markdown (M) and code again (Y), or by the md/code button, keeps one
//   editor and no second copy of its statements: no preview row for a name whose value is
//   just what it writes (`x: 3;`), and a preview row for one worked out (`y: x + 1` → 4);
// - the preview is set off from the code (its own caption, smaller, no `;`);
// - the Runtime play/pause sits left of the tabs, says on/off, and shows an input's editor
//   even for a name the preview leaves out;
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
  await ta.fill("// the starting value\nx: 3; // a comment\ny: x + 1;");
  await settle(page); await settle(page);
  const rows = async () => page.locator(".cell").first().locator(".pv .row[data-p]").allTextContents();
  let r = await rows();
  check(!r.some(t => /^x\b/.test(t)), `${label}: \`x: 3\` is not repeated under its cell (${JSON.stringify(r)})`);
  check(r.some(t => /^y\s*is\s*→?\s*4/.test(t.replace(/\s+/g, " ").trim())), `${label}: \`y: x + 1\` shows 4 (${JSON.stringify(r)})`);
  check(!r.some(t => t.includes(";")), `${label}: the preview is not written as statements`);
  // M then Y, in command mode
  const cell = page.locator(".cell").first();
  await ta.press("Escape"); await cell.press("m"); await settle(page);
  check(await page.locator(".cell").first().evaluate(d => d.classList.contains("mdcell")), `${label}: M makes it Markdown`);
  check((await page.locator(".cell").first().locator(".pv .row").count()) === 0, `${label}: a Markdown cell has no preview`);
  await page.locator(".cell").first().focus(); await page.locator(".cell").first().press("y"); await settle(page); await settle(page);
  const c1 = page.locator(".cell").first();
  check(!(await c1.evaluate(d => d.classList.contains("mdcell"))), `${label}: Y makes it code again`);
  check((await c1.locator("textarea").count()) === 1 && (await c1.locator(".ed").isVisible()), `${label}: one editor`);
  check(!(await c1.locator(".mdview").isVisible()), `${label}: no Markdown view left on the code cell`);
  check((await c1.locator("textarea").inputValue()).includes("// a comment"), `${label}: the comments are kept`);
  r = await rows();
  check(!r.some(t => /^x\b/.test(t)) && r.length === 1, `${label}: after M, Y the preview is as before (${JSON.stringify(r)})`);
  const outText = (await c1.locator(".out").textContent()).trim();
  check(!outText.includes("x: 3"), `${label}: no copy of the code in the output`);
  // the md/code button both ways
  await c1.locator('[data-a="type"]').click(); await settle(page);
  await page.locator(".cell").first().locator('[data-a="type"]').click(); await settle(page); await settle(page);
  check((await page.locator(".cell").first().locator(".ed:visible").count()) === 1, `${label}: the md/code button both ways keeps one editor`);
  r = await rows();
  check(r.length === 1, `${label}: and the normal preview (${JSON.stringify(r)})`);

  // Runtime: the play/pause left of the tabs
  const rt = page.locator("#runtime");
  const box = await rt.boundingBox(), tabs = await page.locator("#tabbar").boundingBox();
  check(box && box.width >= 34 && box.height >= 34, `${label}: the Runtime button is big (${box && box.width}px)`);
  check(box && tabs && box.x < tabs.x, `${label}: it is left of the tabs`);
  const wasOn = (await rt.getAttribute("aria-pressed")) === "true";
  if (wasOn) { await rt.click(); await settle(page); }
  check((await rt.getAttribute("aria-label")) === "Runtime: off", `${label}: it says Runtime: off`);
  await ta.fill("n: Int32;\nm: n * 2;");
  await settle(page); await settle(page);
  r = await rows();
  check(!r.some(t => /^n\b/.test(t)), `${label}: \`n: Int32\` is not repeated with Runtime off (${JSON.stringify(r)})`);
  await rt.click(); await settle(page); await settle(page);
  check((await rt.getAttribute("aria-label")) === "Runtime: on" && (await rt.getAttribute("aria-pressed")) === "true", `${label}: pressed, it says Runtime: on`);
  check((await page.locator('.cell').first().locator('.pv .row.inp[data-p="n"]').count()) === 1, `${label}: in Runtime the input n has its editor`);
  await rt.click(); await settle(page);

  // Markdown: typography, safety, editing, code blocks as newlang with "to a cell"
  await page.locator(".cell").first().locator("textarea").fill("");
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
