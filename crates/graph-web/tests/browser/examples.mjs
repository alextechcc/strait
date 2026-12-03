// Every example of the Examples menu loads, and runs in Runtime, without an error on the
// page (headless Chromium, playwright-core). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/examples.mjs http://127.0.0.1:8799
//
// For each example: the cells and tabs load, no exception reaches the page, every cell is
// drawn, and the Application tab has an editor for each input its visible structs list, and says
// whether its Rust is built; no input is shown twice or under another name (a struct's
// field `page.name` or `page_name` beside the input `name` it is), and the runner's Rust section
// holds no input control and no output value.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
// nothing is being worked out, and has not been for a moment (the notebook is run, then
// the runner built and run: a fixed wait is too short for the larger examples)
const idle = async (page, ms = 240000) => {
  const t = Date.now(); let quiet = 0;
  while (Date.now() - t < ms && quiet < 8) {
    quiet = (await page.evaluate(() => !document.querySelector("#busy").hidden)) ? 0 : quiet + 1;
    await page.waitForTimeout(150);
  }
};
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1300, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  let errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  const ids = await page.evaluate(async () => (await (await fetch("/api/examples")).json()).examples.map(e => e.id));
  for (const id of ids) {
    errors = [];
    await page.selectOption("#examples", id);
    await page.waitForTimeout(600); await idle(page);
    const cells = await page.locator(".cell").count();
    check(cells > 0 && errors.length === 0, `${label} ${id}: loads (${cells} cells) ${errors.length ? JSON.stringify(errors) : ""}`);
    // always live: the Application tab is there (its strip, and the tab), built or saying
    // why not, with an editor for each input its visible structs list
    await idle(page);
    const boxes = await page.locator("#apbody .row.inp").count(), editors = await page.locator("#apbody .inslot .inbox").count();
    const state = (await page.textContent("#rnstate")) || "";
    check(errors.length === 0 && boxes === editors && /built in|doesn't build|not built/.test(state), `${label} ${id}: the Application tab (${boxes} inputs, ${editors} editors; ${state.slice(0, 60)}) ${errors.length ? JSON.stringify(errors) : ""}`);
    if (["inputs", "page", "thermostat", "plain-page"].includes(id)) check(boxes > 0, `${label} ${id}: its visible struct has inputs`);
    // each input once in each visible struct, and none that is another's field under another name
    // (`page.name`, `page_name` beside `name`); the runner's Rust section holds no control or value
    const seen = await page.evaluate(() => {
      const sections = [...document.querySelectorAll("#apexports .ap-x, #aprunner")].map(x => [...x.querySelectorAll(".row.inp")].map(r => r.dataset.p));
      const cells = [...document.querySelectorAll("#cells .row.inp")].map(r => r.dataset.p);
      const d = document.getElementById("rprust");
      return { sections, cells, rust: !d.querySelector(".row.inp, .inslot, .inbox, :is(input, textarea).v, select.v, .ap-out, .ap-val, .rn-out, .rn-value, .rn-state") };
    });
    const all = [...new Set([...seen.sections.flat(), ...seen.cells])];
    const twice = seen.sections.filter(ps => new Set(ps).size !== ps.length);
    const stray = all.filter(p => p.includes(".") || all.some(q => q !== p && (p.endsWith("_" + q) || p.endsWith("." + q))));
    check(!twice.length && !stray.length, `${label} ${id}: no input shown twice or under another name (${JSON.stringify(seen.sections)}; cells ${seen.cells})`);
    check(seen.rust, `${label} ${id}: the runner's Rust section holds no input control and no output value`);
    if (process.env.SHOTS && id === "page") await page.screenshot({ path: `${process.env.SHOTS}/example-${id}-${label}.png` });
  }
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
