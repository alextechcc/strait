// A cell's output shown every way the value can be (headless Chromium, playwright-core), at
// desktop and phone width, in the light and the dark theme. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/outputs.mjs http://127.0.0.1:8799
//
// It checks that
// - a struct shows Pretty (over lines, the default) and Compact (one line) as tabs, and its
//   own `display` and `repr` as Display and Repr; the tab picked is kept for the cell when
//   the cell runs again;
// - a number, and a short list, have one view and no tabs (`→ 42`); a nested list has tabs;
// - the TodoMVC example's page has Graph, Page and Source, Page first: Source is the HTML
//   laid out over lines and highlighted (copying it copies the laid-out text), Graph is what
//   the page keeps, and follows a click in the page;
// - the HTML layout keeps `<pre>` and `<textarea>` exactly, and the colours differ from the
//   text's in both themes;
// - nothing is wider than a phone. `SHOTS=dir` saves screenshots.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const shots = process.env.SHOTS;

for (const [label, viewport, scheme] of [["desktop", { width: 1300, height: 900 }, "light"], ["phone", { width: 390, height: 844 }, "dark"], ["desktop-dark", { width: 1300, height: 900 }, "dark"], ["phone-light", { width: 390, height: 844 }, "light"]]) {
  const full = label === "desktop" || label === "phone";
  const ctx = await browser.newContext({ viewport, colorScheme: scheme, hasTouch: label.startsWith("phone") });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/");
  await page.waitForSelector(".cell .cm-content");
  // (the notebook's panel in front, on a phone)
  await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click().catch(() => {});
  await page.click("#reset").catch(() => {});
  await page.waitForTimeout(500);
  const ta = page.locator(".cell .cm-content").first();
  const out = page.locator(".cell .out").first();
  const tabs = () => out.locator(".viewtabs button").allTextContents();
  const picked = () => out.locator('.viewtabs button[aria-selected="true"]').textContent().catch(() => null);
  const shown = () => out.locator(".viewsrc").textContent().catch(() => "");
  // (`what` may be a function: the words are made once the wait is over)
  const until = async (fn, what, tries = 150) => {
    let ok = false;
    for (let t = 0; t < tries && !ok; t++) { ok = await fn().catch(() => false); if (!ok) await page.waitForTimeout(100); }
    check(ok, `${label}: ${typeof what === "function" ? await what() : what}`);
    return ok;
  };
  const write = async code => { await ta.fill(code); };

  if (full) {
    // a struct: Pretty, Compact, its Display and its Repr
    await write('pt: { x: 1, y: [1, 2], display: "the point (1, 2)", repr: "Pt(1, [1, 2])" }');
    await until(async () => JSON.stringify(await tabs()) === JSON.stringify(["Pretty", "Compact", "Display", "Repr"]), async () => `a struct has Pretty, Compact, Display and Repr (${JSON.stringify(await tabs())})`);
    check(await picked() === "Pretty", `${label}: Pretty is picked first`);
    const pretty = await shown();
    check(pretty.includes("\n  x: 1,") && pretty.includes("\n  y: [1, 2],"), `${label}: Pretty puts each field on a line of its own, indented ${JSON.stringify(pretty)}`);
    check(await out.locator(".viewsrc .k-num").count() > 0, `${label}: Pretty is highlighted`);
    await out.locator(".viewtabs button", { hasText: "Compact" }).click();
    check(!(await shown()).includes("\n") && /x: 1/.test(await shown()), `${label}: Compact is one line (${await shown()})`);
    await out.locator(".viewtabs button", { hasText: "Display" }).click();
    check((await shown()) === "the point (1, 2)", `${label}: Display is its display (${await shown()})`);
    await out.locator(".viewtabs button", { hasText: "Repr" }).click();
    check((await shown()) === "Pt(1, [1, 2])", `${label}: Repr is its repr (${await shown()})`);
    await out.locator(".viewtabs button", { hasText: "Compact" }).click();
    // the cell runs again (a change): Compact stays picked
    await write('pt: { x: 5, y: [1, 2], display: "the point (5, 2)", repr: "Pt(5, [1, 2])" }');
    await until(async () => /x: 5/.test(await shown()), "the cell runs again");
    check(await picked() === "Compact" && !(await shown()).includes("\n"), `${label}: the tab picked is kept for the cell (${await picked()})`);
    if (shots) await page.locator(".cell").first().screenshot({ path: `${shots}/outputs-struct-${label}-${scheme}.png` });

    // a number: one view, no tabs
    await write("n: 42");
    await until(async () => (await shown()).trim() === "42" && (await out.locator(".viewtabs").count()) === 0, "a number has one view and no tabs");
    // a short list: Pretty and Compact are the same: no tabs
    await write("xs: [1, 2, 3]");
    await until(async () => (await shown()).trim() === "[1, 2, 3]" && (await out.locator(".viewtabs").count()) === 0, "a short list has one view and no tabs");
    // a list of structs: laid out
    await write("ys: [{ a: 1, b: [1, 2] }, { a: 2, b: [] }]");
    await until(async () => JSON.stringify(await tabs()) === JSON.stringify(["Pretty", "Compact"]), async () => `a list of structs has Pretty and Compact (${JSON.stringify(await tabs())})`);
    await out.locator(".viewtabs button", { hasText: "Pretty" }).click();
    check((await shown()).split("\n").length >= 6, `${label}: its Pretty is over lines ${JSON.stringify(await shown())}`);

    // the pretty printer: <pre> and <textarea> are kept exactly
    const f = await page.evaluate(() => {
      const F = window.graphFormat;
      const src = '<div class="a"><p>Hello <b>you</b> there</p><pre>  one\n    two  </pre><textarea>a\n  b</textarea><ul><li>x</li><li>y</li></ul><!-- note --></div>';
      return { pretty: F.prettyHtml(src), hl: F.hlHtml('<a href="x" data-k=\'y\'>t</a><!-- c -->') };
    });
    check(f.pretty.includes("<pre>  one\n    two  </pre>"), `${label}: a <pre>'s insides are kept exactly`);
    check(f.pretty.includes("<textarea>a\n  b</textarea>"), `${label}: a <textarea>'s too`);
    check(f.pretty.includes("\n  <p>Hello <b>you</b> there</p>\n") && f.pretty.includes("\n    <li>x</li>\n"), `${label}: elements on lines of their own, indented, inline text as written ${JSON.stringify(f.pretty)}`);
    check(/h-tag">a</.test(f.hl) && /h-attr">href</.test(f.hl) && /h-val">&quot;x&quot;</.test(f.hl) && /h-txt">t</.test(f.hl) && /h-cmt">&lt;!-- c --&gt;</.test(f.hl), `${label}: tags, attribute names, values, text and comments are told apart`);
  }

  // the TodoMVC example: Graph, Page and Source
  await page.selectOption("#examples", "todomvc");
  // (the cell that shows the page: the one that says `todomvc`; the export follows it)
  await until(async () => await page.evaluate(() => [...document.querySelectorAll(".cell .cm-content")].some(t => t.value.startsWith("todomvc:"))), async () => "the page's cell", 600);
  const pageCell = await page.evaluate(() => [...document.querySelectorAll(".cell")].findIndex(c => c.querySelector(".cm-content")?.value.startsWith("todomvc:")));
  const last = page.locator(".cell").nth(pageCell).locator(".out");
  await until(async () => JSON.stringify(await last.locator(".viewtabs button").allTextContents()) === '["Graph","Page","Source"]', async () => `the page has Graph, Page and Source (${JSON.stringify(await last.locator(".viewtabs button").allTextContents())})`, 1500);
  check(await last.locator('.viewtabs button[aria-selected="true"]').textContent() === "Page" && await last.locator("iframe.page").isVisible(), `${label}: Page is picked first, the frame shown`);
  let frame = null;
  for (let i = 0; i < 100 && !frame; i++) { for (const fr of page.frames()) if (await fr.$("#todoapp").catch(() => null)) { frame = fr; break; } if (!frame) await page.waitForTimeout(200); }
  check(!!frame, `${label}: the page is drawn in its frame`);
  // (once the notebook has stopped working: the runs after the first draw the page again)
  await until(async () => await page.locator("#busy").isHidden(), "the notebook has finished working", 1500);
  if (frame) {
    await (await frame.frameElement()).scrollIntoViewIfNeeded();
    await frame.locator(".tm-new").fill("Inspect the source"); await frame.locator(".tm-new").press("Enter");
    await until(async () => (await frame.locator("#todo-list li").count()) === 1, "a todo is added in the page", 300);
  }
  await last.locator(".viewtabs button", { hasText: "Graph" }).click();
  const graph = await last.locator(".viewsrc").textContent();
  check(/what it keeps/.test(graph) && /todos/.test(graph) && graph.includes("Inspect the source"), `${label}: Graph is what the page keeps, with the todo just added ${JSON.stringify(graph.slice(0, 200))}`);
  check(!(await last.locator("iframe.page").isVisible()), `${label}: the frame is hidden behind Graph`);
  await last.locator(".viewtabs button", { hasText: "Source" }).click();
  const src = last.locator(".viewsrc");
  const text = await src.textContent();
  check(text.split("\n").length > 20 && /\n\s+<li [^\n]*id="todo-1"/.test(text), `${label}: Source is the HTML over lines, indented (${text.split("\n").length} lines)`);
  check(/<div [^\n]*id="todoapp"/.test(text) && text.includes("Inspect the source"), `${label}: Source is the page's HTML`);
  check(await src.locator(".h-tag").count() > 20 && await src.locator(".h-attr").count() > 20 && await src.locator(".h-val").count() > 20, `${label}: Source is highlighted`);
  const colours = await src.evaluate(el => ["h-tag", "h-attr", "h-val", "h-txt"].map(k => getComputedStyle(el.querySelector("." + k)).color));
  check(new Set(colours).size >= 3, `${label} (${scheme}): tags, attributes and values have colours of their own ${JSON.stringify(colours)}`);
  const bg = await src.evaluate(el => getComputedStyle(el).backgroundColor);
  check(scheme === "dark" ? !/255, 255, 255/.test(bg) : true, `${label}: the source's background follows the theme (${bg})`);
  // copying it copies the laid-out text
  const copied = await src.evaluate(el => { const r = document.createRange(); r.selectNodeContents(el); const s = getSelection(); s.removeAllRanges(); s.addRange(r); return s.toString(); });
  check(copied === text && copied.includes("\n"), `${label}: copying the source copies the laid-out text`);
  await page.evaluate(() => getSelection().removeAllRanges());
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  check(wide <= 0, `${label}: nothing is wider than the page (${wide}px over)`);
  if (shots) {
    await src.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${shots}/outputs-source-${label}-${scheme}.png` });
    await last.locator(".viewtabs button", { hasText: "Page" }).click();
    await last.locator("iframe.page").scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${shots}/outputs-page-${label}-${scheme}.png` });
  }
  // the pick is kept: Source again, after the page changed
  await last.locator(".viewtabs button", { hasText: "Source" }).click();
  check(await last.locator('.viewtabs button[aria-selected="true"]').textContent() === "Source", `${label}: Source stays picked`);
  check(errors.length === 0, `${label}: no error reached the page ${errors.length ? JSON.stringify(errors) : ""}`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
