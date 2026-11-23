// The Inputs pane: one renderer over the Ui schema (graph-ui), the same for every kind
// wherever it is (headless Chromium, playwright-core). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/inputs.mjs http://127.0.0.1:8799
//
// It checks, on the example "Inputs of many shapes", that
// - a text is between double quotes at the top (`code`), in an option (`note`), in a list
//   of structs (`items[0].name`) and as a map's name (`prices`);
// - an input not given says so and has "give"; typing gives it, ✕ takes it back;
// - an empty text can be given;
// - a text typed with a quote in it is that text (the quote is not the end of it);
// - a choice of structs is a variant to pick, then its fields;
// - a value the program refuses is not taken, and the editor says why;
// - nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1300, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
  await page.selectOption("#examples", "inputs"); await page.waitForTimeout(2500);
  if (await page.locator("#runtime").getAttribute("aria-pressed") !== "true") await page.click("#runtime");
  await page.waitForTimeout(3000);
  const row = p => page.locator(`.row.inp[data-p="${p}"]`);
  const settle = () => page.waitForTimeout(1200);
  // the value an input was given: the hint after its set in the cell's text (none: not given)
  const given = p => page.evaluate(p => document.querySelector(`.hint .hn[data-p="${p}"] .hv`)?.textContent ?? null, p);

  // every input has an editor, none given yet
  const names = ["id", "code", "note", "size", "shape", "prices", "rush", "items"];
  for (const n of names) check(await row(n).locator(".inbox.unset").count() === 1, `${label}: ${n} has its editor, not given`);
  check(await row("code").locator(".ingive").isVisible(), `${label}: an input not given has "give"`);

  // a text at the top is between double quotes
  const quotes = async loc => (await loc.locator(".vwrap.vquoted > .vq").allInnerTexts()).join("");
  check(await quotes(row("code")) === '""', `${label}: a text at the top is between double quotes`);
  await row("code").locator("input.vtext").fill("ABC"); await settle();
  check(await given("code") === '"ABC"', `${label}: typing gives the text (${await given("code")})`);
  check(await row("code").locator(".inbox.unset").count() === 0 && await row("code").locator(".intake").isVisible(), `${label}: once given, it can be taken back`);
  // refused: the last value stays, and the editor says why
  await row("code").locator("input.vtext").fill("abc"); await settle();
  check(await given("code") === '"ABC"' && await row("code").locator(".inwhy").count() === 1, `${label}: a text outside the set is not taken, and the editor says why`);
  await row("code").locator("input.vtext").fill("XYZ"); await settle();
  check(await given("code") === '"XYZ"', `${label}: and the next one is taken`);
  await row("code").locator(".intake").click(); await settle();
  check(await given("code") == null && await row("code").locator(".inbox.unset").count() === 1, `${label}: ✕ takes the value back`);

  // an option of a text: None, or Some and the same quoted box; an empty text is a value
  await row("note").locator("select").first().selectOption({ label: "Some" }); await settle();
  check(await quotes(row("note")) === '""', `${label}: a text in an option is between double quotes`);
  check(await given("note") === '""', `${label}: an empty text can be given (${await given("note")})`);
  await row("note").locator("input.vtext").fill('say "hi"'); await settle();
  check(await given("note") === '"say \\"hi\\""', `${label}: a quote typed is part of the text (${await given("note")})`);
  await row("note").locator("select").first().selectOption({ label: "None" }); await settle();
  check(await given("note") === "None", `${label}: None is given as None`);

  // a list of structs: a text in a row is quoted the same way
  await row("items").locator(".vadd").click(); await settle();
  check(await quotes(row("items")) === '""', `${label}: a text in a list's struct is between double quotes`);
  await row("items").locator("input.vtext").first().fill("pen"); await settle();
  check(await given("items") === '[{ name: "pen", qty: 1 }]', `${label}: a list of structs is given (${await given("items")})`);

  // a map: its names are texts, quoted
  await row("prices").locator(".vadd").click(); await settle();
  check(await quotes(row("prices")) === '""', `${label}: a map's name is between double quotes`);
  await row("prices").locator("input.vtext").first().fill("ink");
  await row("prices").locator("input.vnum").first().fill("12"); await settle();
  check(await given("prices") === "{ ink: 12 }", `${label}: a map is given (${await given("prices")})`);

  // tags, a Bool, a number, a choice of structs
  await row("size").locator("select").selectOption({ label: "Large" }); await settle();
  check(await given("size") === "Large", `${label}: a tag is picked`);
  await row("rush").locator("input[type=checkbox]").check(); await settle();
  check(await given("rush") === "true", `${label}: a Bool is given`);
  await row("id").locator("input.vnum").fill("7"); await settle();
  check(await given("id") === "7", `${label}: a number is given`);
  await row("id").locator("input.vnum").fill("0"); await settle();
  check(await given("id") === "7" && await row("id").locator(".inwhy").count() === 1, `${label}: a number outside its set is not taken`);
  await row("id").locator("input.vnum").fill("7"); await settle();
  await row("shape").locator("select").first().selectOption({ label: "Square" }); await settle();
  await row("shape").locator("input.vnum").first().fill("2.5"); await settle();
  check(await given("shape") === '{ kind: "square", side: 2.5.float }', `${label}: a choice of structs: the variant, then its fields (${await given("shape")})`);
  await row("shape").locator("input.vnum").first().fill("inf"); await settle();
  check(await row("shape").locator(".inwhy").count() === 1 && (await given("shape")).includes("2.5"), `${label}: inf is refused with a reason (the language does not write it)`);
  await row("shape").locator("input.vnum").first().fill("2.5"); await settle();

  // everything given: the order's label is known
  await row("code").locator("input.vtext").fill("ABC"); await settle();
  const labelText = await given("label");
  check(labelText === '"ABC x1"', `${label}: what follows from the inputs is worked out (${labelText})`);
  check(errors.length === 0, `${label}: nothing throws ${JSON.stringify(errors)}`);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/inputs-${label}.png`, fullPage: true });
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
