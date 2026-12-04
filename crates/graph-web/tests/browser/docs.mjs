// The Docs pane (headless Chromium, playwright-core; run as tests/browser/cells.mjs is):
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/docs.mjs http://127.0.0.1:8799 [screenshot dir]
//
// It checks that
// - a library's items are grouped as Types (with Interfaces and Tags) and Operations (behind
//   a field, or without one), never as names and sets;
// - an item's page shows its definition once, laid out (one field to a line) and highlighted,
//   with a field's doc comment beside the field, and no list of the fields under it; its name
//   is not repeated in a heading or in the crumbs;
// - a type's page lists the operations its values have (fields, in field form) and its
//   operators as they are written (`a + b`), each with the field it is short for and where it
//   comes from;
// - the backlinks: `text_operators` lists the types that have it and what narrows by it or
//   copies it in (the notebook's too), a number type what narrows by it, `format` the fields
//   it is behind and what uses it; each a link to that item's page;
// - search, back, the item under the cursor and the Book button still work;
// - at phone width nothing is wider than the screen, and the items fold away on an item's
//   page; light and dark both draw.
import { createRequire } from "node:module";
import fs from "node:fs";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const shots = process.argv[3] || "";
if (shots) fs.mkdirSync(shots, { recursive: true });

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const settle = (page, ms = 700) => page.waitForTimeout(ms);
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

async function open(width, height, colorScheme = "light") {
  const ctx = await browser.newContext({ viewport: { width, height }, colorScheme });
  const page = await ctx.newPage();
  page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
  const errors = []; page.on("pageerror", e => errors.push(e.message));
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  await page.selectOption("#panels", "-reset"); await settle(page, 300);
  await page.click("#reset"); await settle(page, 500);
  return { page, errors };
}
const shot = async (page, name) => { if (shots) await page.screenshot({ path: `${shots}/${name}.png` }); };
const body = page => page.locator("#docsbody");
const go = async (page, name) => { await page.locator(`#docsbody .docside a[data-item="${name}"]`).first().click(); await settle(page); };
const link = (page, sel, name) => page.locator(`#docsbody ${sel} a[data-item="${name}"]`);
const section = (page, title) => page.locator("#docsbody .doc-rel", { has: page.locator(`h2:text-is("${title}")`) });

// ---------------------------------------------------------------- desktop, light
{
  const { page, errors } = await open(1400, 900);
  await page.selectOption("#panels", "docs"); await settle(page, 1500);
  const side = await page.locator("#docsbody .docside").innerText();
  check(/TYPES/i.test(side) && /OPERATIONS/i.test(side), "the library's items are grouped as Types and Operations");
  check(!/\bSets\b|\bNames\b/.test(side), "not as names and sets");
  const top = await page.locator("#docsbody .docside .ds-top").allInnerTexts();
  check(top[0]?.toUpperCase() === "TYPES" && top[1]?.toUpperCase() === "OPERATIONS", `Types come first, then Operations (${top.join(", ")})`);
  const kinds = await page.locator("#docsbody .docside .ds-kind").allInnerTexts();
  check(["Interfaces", "Tags", "Behind a field", "Operations without a field"].every(k => kinds.includes(k)), `with Interfaces, Tags, Behind a field and Operations without a field (${kinds.join(", ")})`);
  const inGroup = async (kind, name) => (await page.locator("#docsbody .docside .ds-group", { has: page.locator(`.ds-kind:text-is("${kind}")`) }).locator(`a[data-item="${name}"]`).count()) > 0;
  check(await inGroup("Interfaces", "text_operators"), "text_operators is an interface");
  check(await inGroup("Behind a field", "format") && await inGroup("Operations without a field", "join"), "format is behind a field, join has none");
  check((await page.locator('#docsbody .docside .ds-group:first-of-type a[data-item="Str"]').count()) === 1 || (await page.locator("#docsbody .docside a").first().getAttribute("data-item")) === "Rational", "the language's sets lead the types");
  await shot(page, "library-light");

  // an item's page: the definition once, laid out, no field list, no repeated name
  await go(page, "List");
  const def = await page.locator("#docsbody .doc-def").first().innerText();
  check(/^List: \{\n    len: +Nat,\n    self\[i: Nat: < len\]: _,\n    first: +self\[0\],\n    rest: +self\[1\.\.\],/.test(def), `the definition is laid out one field to a line (${JSON.stringify(def.slice(0, 60))})`);
  check((await page.locator("#docsbody .doc-def .k-def, #docsbody .doc-def [class^=k-]").count()) > 5, "and highlighted as a cell is");
  check((await page.locator("#docsbody .doc-def").count()) === 1, "shown once");
  check((await page.locator("#docsbody .doc-fields").count()) === 0, "with no list of its fields under it");
  check(/\/\/\/ The members added up\.\n\s*sum: match len/.test(def), "a field's doc comment is beside the field, on the line above it");
  check(((await page.locator("#docsbody .docmain").innerText()).match(/The members added up/g) || []).length === 1, "and only there");
  check(!/List/.test(await page.locator("#docsbody .doccrumbs").innerText()), "the crumbs do not repeat the name");
  check((await page.locator("#docsbody .docmain h1").count()) === 0, "nor does a heading");
  await shot(page, "list-light");

  // a number type: what narrows by it, its operations and operators
  await go(page, "Int");
  check(await link(page, ".doc-rel", "Nat").count() > 0 && await link(page, ".doc-rel", "Int32").count() > 0, "Int is narrowed by Nat and Int32");
  const ops = await section(page, "Operations").innerText();
  check(/\.abs/.test(ops) && /\.floor/.test(ops) && /\(2 - 5\)\.abs/.test(ops), "Int's operations: its values' fields, with an example in field form");
  const opers = await section(page, "Operators").innerText();
  check(/a \+ b/.test(opers) && /add/.test(opers) && /a < b/.test(opers) && /-a/.test(opers), "its operators as written, with the field each is short for");
  check(await link(page, ".doc-rel", "number_operators").count() > 0 && await link(page, ".doc-rel", "Add").count() > 0, "and where they come from: number_operators, the family Add");
  check(!/\b(function|method|call)\b/i.test(await page.locator("#docsbody .docmain").innerText()), "no 'function', 'method' or 'call'");
  await shot(page, "int-light");

  // text_operators: what has it, and its page links on
  await go(page, "text_operators");
  check(/interface/i.test(await page.locator("#docsbody .doc-head .doc-badge").innerText()), "text_operators is marked an interface");
  check(await link(page, ".doc-rel", "Str").count() > 0, "text_operators lists Str as having it");
  await link(page, ".doc-rel", "Str").first().click(); await settle(page);
  const strOps = await section(page, "Operations").innerText();
  check(/\.len/.test(strOps) && /\.upper/.test(strOps) && /\.chars/.test(strOps), "Str's page lists len, upper, chars");
  check(/a < b/.test(await section(page, "Operators").innerText()) && await link(page, ".doc-rel", "text_operators").count() > 0, "and its < from text_operators");
  await shot(page, "str-light");

  // format: the fields it is behind, and what uses it
  await go(page, "format");
  const behind = await section(page, "Behind a field").innerText();
  check(/value of Template/.test(behind) && /html of Html/.test(behind) && /repr of List/.test(behind), `format is behind Template's value, Html's html, List's repr (${behind.replace(/\n/g, " ").slice(0, 120)})`);
  check(await link(page, ".doc-rel", "html_part").count() > 0 || await link(page, ".doc-rel", "Template").count() > 0, "and lists what uses it");
  await go(page, "join");
  check(/No type has a field that is its answer/.test(await section(page, "Behind a field").innerText()), "join says it has no field");

  // search, and back
  await page.fill("#docsq", "upper"); await settle(page, 1200);
  check(/Results/.test(await page.locator("#docsbody h2").first().innerText()) && await page.locator('#docsbody a[data-item="Str"]').count() > 0, "a search for upper finds Str");
  await page.click("#docsprev"); await settle(page);
  check((await page.inputValue("#docsq")) === "" && /^List|^text_operators|^format/.test(await page.locator("#docsbody .doc-def").first().innerText()), "back leaves the search");

  // the notebook's own names: in the groups, and in the library's backlinks
  await page.locator(".cell .cm-content").first().fill("/// A room.\nRoom: { w: Int32, h: Int32, area: w * h };\nkitchen: Room: { w: 3, h: 4 };\nP: EqualByFields: { x: Int32 };\nT: text_operators: { };");
  await settle(page, 2500);
  await page.selectOption("#docsfile", "notebook"); await settle(page, 1200);
  const nb = await page.locator("#docsbody .docside").innerText();
  check(/Room/.test(nb) && /kitchen/.test(nb) && /Values of Room/.test(nb), "the notebook's names are grouped too: kitchen is a value of Room");
  await go(page, "Room");
  check(await link(page, ".doc-rel", "kitchen").count() > 0, "Room is narrowed by kitchen");
  check(/area: w \* h/.test(await page.locator("#docsbody .doc-def").innerText()), "Room's definition shows area");
  await page.selectOption("#docsfile", "library"); await settle(page, 1200);
  await go(page, "text_operators");
  check(await link(page, ".doc-rel", "T").count() > 0, "text_operators lists the notebook's T, which narrows by it");
  await go(page, "EqualByFields");
  check(await link(page, ".doc-rel", "P").count() > 0, "EqualByFields lists the notebook's P, which narrows by it");
  await shot(page, "equal-by-fields-notebook-light");

  // the item under the cursor: a cell clicked shows its items
  await page.locator(".cell .cm-content").first().click(); await settle(page, 1200);
  check(/Cell/.test(await page.locator("#docsbody .docmain").innerText()) && await page.locator('#docsbody .doc-entry .doc-name').count() >= 3, "a cell clicked shows its names, each once");
  // the Book button
  await page.locator("#docsbook").click(); await settle(page);
  check(await page.locator("#bookbody").isVisible(), "the Book button opens the Book");
  check(errors.length === 0, `no page errors (${errors.join("; ")})`);
}

// ---------------------------------------------------------------- desktop, dark
{
  const { page, errors } = await open(1400, 900, "dark");
  await page.selectOption("#panels", "docs"); await settle(page, 1500);
  await go(page, "Int");
  const bg = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  check(bg !== "rgb(255, 255, 255)" && bg !== "rgb(238, 241, 245)", `dark draws dark (${bg})`);
  await shot(page, "int-dark");
  await go(page, "List"); await shot(page, "list-dark");
  check(errors.length === 0, `no page errors in dark (${errors.join("; ")})`);
}

// ---------------------------------------------------------------- phone
for (const scheme of ["light", "dark"]) {
  const { page, errors } = await open(390, 800, scheme);
  await page.selectOption("#panels", "docs"); await settle(page, 1500);
  const wide = () => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  check(await wide() <= 0, `${scheme}, phone: the library's page is no wider than the screen`);
  await shot(page, `library-phone-${scheme}`);
  await page.locator('#docsbody .docside a[data-item="Int"]').first().click(); await settle(page);
  check(await wide() <= 0, `${scheme}, phone: Int's page is no wider than the screen`);
  check(!(await page.locator("#docsbody details.docside").evaluate(d => d.open)), `${scheme}, phone: the items fold away on an item's page`);
  await shot(page, `int-phone-${scheme}`);
  await page.locator("#docsbody details.docside > summary").click(); await settle(page, 300);
  await page.locator('#docsbody .docside a[data-item="text_operators"]').first().click(); await settle(page);
  check(await link(page, ".doc-rel", "Str").count() > 0 && await wide() <= 0, `${scheme}, phone: text_operators's page`);
  await shot(page, `text-operators-phone-${scheme}`);
  check(errors.length === 0, `no page errors (${errors.join("; ")})`);
}

await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
