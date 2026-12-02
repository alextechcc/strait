// The Book panel (headless Chromium, playwright-core; run as tests/browser/cells.mjs is):
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/book.mjs http://127.0.0.1:8799
//
// At desktop width (1600, where the side group is wide enough for the contents beside the
// page; narrower, they open over it as on a phone): the Panels menu and the Docs pane's Book button open it; the contents
// fold and mark the page shown; a link in a page, prev/next, back and forward move in the
// pane; the prelude's page has its include; Rust is highlighted as Rust; a search finds a
// page; an example copied goes into a new cell; the page last read is kept over a reload;
// `#book-<path>@<heading>` opens the pane there, and a page the book does not have says so.
// At phone width: the contents open over the page and close when a page is picked, a copy
// goes to the notebook's tab, and nothing is wider than the screen.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

async function open(width, height) {
  const ctx = await browser.newContext({ viewport: { width, height } });
  const page = await ctx.newPage();
  page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
  const errors = []; page.on("pageerror", e => errors.push(e.message));
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  await page.evaluate(() => { for (const k of Object.keys(localStorage)) if (k.startsWith("graph.book")) localStorage.removeItem(k); });
  await page.selectOption("#panels", "-reset"); await page.waitForTimeout(300);
  return { page, errors };
}
const title = page => page.locator("#bookbody .bookpage h1").first().textContent().catch(() => "");
const current = page => page.locator("#booknav a[aria-current]").getAttribute("data-path").catch(() => null);
const settle = page => page.waitForTimeout(350);

// ---------------------------------------------------------------- desktop
{
  // (wide enough that the side group, where the Book opens, has its contents beside the page)
  const { page, errors } = await open(1600, 900);
  check((await page.locator("#work .dv-tab", { hasText: /^\s*Book\s*$/ }).count()) === 1, "the Book is open by default, beside the notebook");
  await page.selectOption("#panels", "book"); await settle(page);
  check(await page.locator("#bookbody").isVisible(), "the Panels menu opens the Book");
  check((await title(page)).trim() === "The language" && (await current(page)) === "README.md", `it starts on the first page, marked in the contents (${await title(page)})`);
  check((await page.locator("#booknav a[data-path]").count()) > 60, "the contents list every page");
  // a chapter folded open, and a page picked
  check(!(await page.locator('#booknav a[data-path="structs/given-and-computed-fields.md"]').isVisible()), "a chapter's pages are folded");
  await page.locator('#booknav .bk-ch[data-key="structs/README.md"] .bk-fold').click();
  check(await page.locator('#booknav a[data-path="structs/given-and-computed-fields.md"]').isVisible(), "and open on its fold button");
  await page.locator('#booknav a[data-path="match/README.md"]').click(); await settle(page);
  check((await title(page)).trim() === "Match" && (await current(page)) === "match/README.md", "a page picked in the contents is shown and marked");
  check(await page.locator('#booknav a[data-path="match/arms-over-structs.md"]').isVisible(), "the chapter of the page shown is open");
  // a link to another page
  const link = page.locator('#bookbody .bookpage a[href^="#book-"]').first();
  const target = (await link.getAttribute("href")).replace(/^#book-/, "").split("@")[0];
  await link.click(); await settle(page);
  check((await current(page)) === target, `a link in a page goes to ${target} in the pane`);
  check(!(await page.url()).includes("#book-"), "the address is left as it is");
  // back and forward
  await page.locator("#bookprev").click(); await settle(page);
  check((await current(page)) === "match/README.md", "back");
  await page.locator("#booknext").click(); await settle(page);
  check((await current(page)) === target, "forward");
  await page.locator("#bookprev").click(); await settle(page);
  // next and previous
  await page.locator("#bookbody .bk-next").click(); await settle(page);
  check((await current(page)) === "match/arms-over-structs.md", "next goes to the chapter's first page");
  await page.locator("#bookbody .bk-prev").click(); await settle(page);
  check((await current(page)) === "match/README.md", "previous comes back");
  // the prelude's page has the file it includes
  await page.locator('#booknav .bk-ch[data-key="library/README.md"] .bk-fold').click();
  await page.locator('#booknav a[data-path="library/prelude.md"]').click(); await settle(page);
  const prelude = await page.locator("#bookbody .bookpage").textContent();
  const longest = await page.locator("#bookbody .mdcode pre").evaluateAll(ps => Math.max(...ps.map(p => p.textContent.split("\n").length)));
  check(!prelude.includes("{{#include") && longest > 200, `the prelude's include is resolved (${longest} lines)`);
  check((await page.locator('#bookbody .mdcode[data-lang="graph"] .k-def').count()) > 10, "graph blocks are highlighted as cells are");
  // Rust
  await page.evaluate(() => { location.hash = "#book-rust/what-the-compiler-makes.md"; }); await settle(page);
  check((await current(page)) === "rust/what-the-compiler-makes.md", "a #book- address opens a page");
  check((await page.locator('#bookbody .mdcode[data-lang="rust"] .k-rk').count()) > 0, "Rust blocks are highlighted as Rust");
  check((await page.locator('#bookbody .mdcode[data-lang="rust"] .bk-copy').count()) === 0, "a Rust block has no copy button");
  // search
  await page.fill("#bookq", "arms structs"); await page.waitForTimeout(600);
  const hit = page.locator('#bookbody .bk-hits a[data-path="match/arms-over-structs.md"]');
  check((await hit.count()) === 1, "a search finds the page");
  check((await page.locator("#bookbody .bk-hits mark").count()) > 0, "with its words marked");
  await hit.click(); await settle(page);
  check((await current(page)) === "match/arms-over-structs.md" && (await page.inputValue("#bookq")) === "", "a result opens its page and leaves the search");
  // an example copied into a new cell
  const cellsBefore = await page.locator(".cell .cm-content").count();
  const block = page.locator('#bookbody .mdcode[data-lang="graph"]').first();
  const code = await block.locator("pre").textContent();
  await block.locator(".bk-copy").click(); await page.waitForTimeout(800);
  const texts = await page.locator(".cell .cm-content").evaluateAll(ts => ts.map(t => t.value));
  check(texts.includes(code) && texts.length >= cellsBefore, `the example is in a cell (${texts.length} cells)`);
  check((await block.locator(".bk-copy").textContent()).includes("copied"), "the button says it was copied");
  // the page last read is kept
  await page.reload(); await page.waitForSelector(".cell .cm-content", { state: "attached" }); await page.waitForTimeout(600);
  await page.selectOption("#panels", "book"); await settle(page);
  check((await current(page)) === "match/arms-over-structs.md", "the page last read is kept over a reload");
  // a deep link to a heading
  await page.goto(base + "/#book-data/lists.md@lists-with-no-end"); await page.waitForSelector(".cell .cm-content", { state: "attached" }); await page.waitForTimeout(900);
  check((await current(page)) === "data/lists.md", "#book-data/lists.md@… opens the page");
  const h = page.locator("#bk-lists-with-no-end");
  const hb = await h.boundingBox(), bb = await page.locator("#bookbody").boundingBox();
  check(hb && hb.y >= bb.y - 2 && hb.y < bb.y + 80, "scrolled to its heading");
  // a page the book does not have
  await page.evaluate(() => { location.hash = "#book-no/such-page.md"; }); await settle(page);
  check(/no such page/.test(await page.locator("#bookbody").textContent()), "a page the book does not have says so");
  // the Docs pane's Book button, the contents hidden and shown
  await page.locator("#work .dv-tab", { hasText: "Docs" }).first().click(); await settle(page);
  await page.locator("#docsbook").click(); await settle(page);
  check(await page.locator("#bookbody").isVisible(), "the Docs pane's Book button opens the Book");
  await page.locator("#booktoc").click();
  check(!(await page.locator("#booknav").isVisible()), "☰ hides the contents");
  await page.locator("#booktoc").click();
  check(await page.locator("#booknav").isVisible(), "and shows them");
  check(errors.length === 0, `no errors ${JSON.stringify(errors)}`);
  await page.context().close();
}

// ---------------------------------------------------------------- phone
{
  const { page, errors } = await open(390, 844);
  await page.selectOption("#panels", "book"); await settle(page);
  check(await page.locator("#bookbody").isVisible(), "a phone: the Panels menu opens the Book");
  check(!(await page.locator("#booknav").isVisible()), "its contents are folded away");
  await page.locator("#booktoc").click();
  check(await page.locator("#booknav").isVisible(), "☰ shows them over the page");
  await page.locator('#booknav .bk-ch[data-key="getting-started/README.md"] .bk-fold').click();
  await page.locator('#booknav a[data-path="getting-started/patterns.md"]').click(); await settle(page);
  check((await title(page)).trim() === "Patterns" && !(await page.locator("#booknav").isVisible()), "a page picked shows it and folds the contents away");
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  check(wide <= 390, `nothing is wider than the screen (${wide})`);
  await page.fill("#bookq", "patterns"); await page.waitForTimeout(600);
  check((await page.locator("#bookbody .bk-hits li").count()) > 0, "a search on a phone");
  await page.fill("#bookq", ""); await settle(page);
  const block = page.locator('#bookbody .mdcode[data-lang="graph"]').first();
  const code = await block.locator("pre").textContent();
  await block.locator(".bk-copy").click(); await page.waitForTimeout(800);
  check(await page.locator(".cell .cm-content").first().isVisible(), "a copy goes to the notebook's tab");
  const texts = await page.locator(".cell .cm-content").evaluateAll(ts => ts.map(t => t.value));
  check(texts.includes(code), "with the example in a cell");
  check(errors.length === 0, `no errors ${JSON.stringify(errors)}`);
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
