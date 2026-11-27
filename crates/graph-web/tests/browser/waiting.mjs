// "waiting for its inputs…" goes away when the inputs are given: every example of the
// Examples menu, on a phone (touch, a phone's viewport and user agent) and on a desktop
// (headless Chromium, playwright-core). The server builds and runs Rust for this (see
// application.mjs). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/waiting.mjs http://127.0.0.1:8799
//
// For each example it checks that
// - every input of the program has an editor, at its cell or in the Application tab (also
//   when the Rust does not build), and only this notebook's inputs are there (not those of
//   the example before);
// - a cell that waits says which inputs it waits for, each one in the pane, and a
//   definition (a struct with fields not known) never waits;
// - every input the program does not take says so beside its editor, not only one of them;
// - with every input given by typing and tapping (numbers, texts, choices, rows of lists,
//   of pairs and of structs, a Bool), no cell waits, nothing is refused, and the values
//   are shown.
// Then, in a notebook of its own: an input whose set's start is outside it is not given
// until a value of it is typed; a name a cell waits for is a button that goes to the
// input's control; typing as a phone's keyboard does (a composition) gives the value; the
// page opened again has its controls and what was typed into them.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium, devices } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const only = process.argv[3];
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };

// What is typed into each example's inputs: [what, input, which box of its row, value].
//   type: a text or number box; pick: a choice (by its label); add: one more row of a list;
//   tick: a Bool
const fills = {
  narrowing: [["type", "age", 0, "20"]],
  room: [["type", "h", 0, "3"]],
  match: [["type", "n", 0, "5"]],
  rust: [["type", "a", 0, "2"], ["type", "b", 0, "3"], ["type", "count", 0, "4"], ["add", "clicks"]],
  units: [["type", "distance_amount", 0, "100"], ["type", "taken_amount", 0, "9.58"]],
  sensor: [["add", "samples"], ["type", "samples", 0, "2000"], ["type", "avg", 0, "1.5"], ["type", "last", 0, "1"], ["tick", "alarm"]],
  "plain-page": [["type", "count", 0, "3"], ["type", "name", 0, "Ann"]],
  // (`selected` is one of the users' ids: picked among them once they are given)
  page: [["add", "users"], ["type", "users", 0, "u1"], ["type", "users", 1, "Ann"], ["type", "users", 2, "u2"], ["type", "users", 3, "Bob"],
    ["pick", "selected", 0, '"u1"'], ["add", "comments"], ["type", "comments", 0, "u1"], ["type", "comments", 1, "hello"]],
  inputs: [["type", "number", 0, "5"], ["type", "code", 0, "ABC"], ["pick", "note", 0, "Some"], ["type", "note", 0, "fragile"], ["pick", "size", 0, "Large"],
    ["pick", "shape", 0, "Square"], ["type", "shape", 0, "2"], ["add", "prices"], ["type", "prices", 0, "tea"], ["type", "prices", 1, "3"], ["tick", "rush"],
    ["add", "items"], ["type", "items", 0, "pen"], ["type", "items", 1, "2"]],
};
// a value that shows the inputs were taken: [the name shown in a cell, what it is]
const shows = {
  narrowing: ["older", /^21$/], inputs: ["label", /^"ABC x1"$/], page: ["selected", /^"u1"$/], sensor: ["avg", /^1\.5/],
};

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const kinds = [
  ["phone", { ...devices["Pixel 7"], viewport: { width: 390, height: 844 } }],
  ["desktop", { viewport: { width: 1300, height: 1000 } }],
];
for (const [label, options] of kinds) {
  const phone = label === "phone";
  const ctx = await browser.newContext(options);
  const page = await ctx.newPage();
  let errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  // nothing is being worked out, and has not been for a moment (a build may take a while)
  const idle = async (ms = 240000, polls = 8) => {
    const t = Date.now(); let quiet = 0;
    while (Date.now() - t < ms) {
      const busy = await page.evaluate(() => !document.querySelector("#busy").hidden);
      quiet = busy ? 0 : quiet + 1;
      if (quiet >= polls) return true;
      await page.waitForTimeout(150);
    }
    return false;
  };
  // an input's control: at the cell that declares it, else in the Application tab (opened)
  const row = p => page.locator(`#cells .row.inp[data-p="${p}"]`);
  const control = async p => {
    if (await row(p).count()) {
      // (on a phone the notebook is a tab of its own)
      if (!(await row(p).first().isVisible())) { await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click(); await page.waitForTimeout(300); }
      return row(p);
    }
    // (a parameter of the Rust that is no input of the program is a row of the Application
    // tab's "The runner also takes", never under the Rust's curtain)
    await page.evaluate(() => document.getElementById("rnopen").click()); await page.waitForTimeout(300);
    return page.locator(`#apbody .row.inp[data-p="${p}"]`);
  };
  const press = async l => { await l.scrollIntoViewIfNeeded(); if (phone) await l.tap(); else await l.click(); };
  const state = () => page.evaluate(() => ({
    rows: [...new Set([...document.querySelectorAll("#cells .row.inp, #apbody .row.inp")].map(r => r.dataset.p))],
    // each cell that waits: the inputs it names
    waits: [...document.querySelectorAll(".cell .res .note")].filter(n => /waiting for its inputs/.test(n.textContent)).map(n => ({
      cell: n.closest(".cell").querySelector(".cm-content").value.split("\n").find(l => l.trim() && !l.trim().startsWith("//")) || "",
      names: [...n.querySelectorAll(".waitin")].map(b => b.dataset.in), text: n.textContent })),
    refused: [...new Set([...document.querySelectorAll("#cells .row.inp, #apbody .row.inp")].filter(r => r.querySelector(".inbox.refused")).map(r => r.dataset.p + ": " + r.querySelector(".inwhy")?.textContent))],
    state: document.querySelector("#rnstate").textContent,
  }));
  const hint = p => page.evaluate(p => document.querySelector(`.hint .hn[data-p="${p}"] .hv`)?.textContent ?? null, p);
  const ids = await page.evaluate(async () => (await (await fetch("/api/examples")).json()).examples.map(e => e.id));
  for (const id of ids) {
    if (only && id !== only) continue;
    if (only === "-") break;
    errors = [];
    await page.selectOption("#examples", id);
    await page.waitForTimeout(600);
    check(await idle(), `${label} ${id}: loads`);
    const inputs = await page.evaluate(async () => ((await (await fetch("/api/flow?given=[]")).json()).inputs || []).map(i => i.path).sort());
    let s = await state();
    // (the pane may have more: what an exported struct takes, which `run` gives it)
    check(inputs.every(n => s.rows.includes(n)), `${label} ${id}: each input of the program has an editor (${s.rows}; the program's: ${inputs})`);
    const runs = await page.evaluate(async () => { const r = await (await fetch("/api/runner", { method:"POST", body:"" })).json(); return r.describe ? r.describe.inputs.map(i => i[0]) : null; });
    check(s.rows.every(n => inputs.includes(n) || runs?.includes(n)), `${label} ${id}: and only this notebook's inputs (${s.rows}; run's: ${runs})`);
    check(s.waits.every(w => w.names.length && w.names.every(n => s.rows.includes(n))), `${label} ${id}: a cell that waits says which inputs it waits for, each with its control ${JSON.stringify(s.waits.filter(w => !w.names.length || !w.names.every(n => s.rows.includes(n))).map(w => w.cell + " → " + w.names))}`);
    // a waiting cell names an input not taken; each of those says so beside its editor
    const named = [...new Set(s.waits.flatMap(w => [...w.text.matchAll(/(\w+) \([^)]*is not taken\)/g)].map(m => m[1])))];
    check(named.every(n => s.refused.some(r => r.startsWith(n + ": "))), `${label} ${id}: every input not taken says so beside its editor (${named}; ${s.refused.map(r => r.split(":")[0])})`);
    for (const [what, name, k, value] of fills[id] || []) {
      // (what the last value given changes is drawn first: a control drawn again while it
      // is tapped is no longer the one tapped)
      await idle(240000, 3);
      const r = await control(name);
      // (a list is added to by typing in its empty row, the last)
      if (what === "add") await press(r.locator(".vrow.vnew input.v").first());
      else if (what === "tick") await press(r.locator("input[type=checkbox]").first());
      else if (what === "pick") await r.locator("select").nth(k).selectOption({ label: value });
      else {
        const box = r.locator("input.v").nth(k);
        await press(box);
        await box.fill("");
        await page.keyboard.type(value, { delay: 15 });
      }
      await page.waitForTimeout(120);
    }
    // (on a phone nothing more is done: no Enter, no tap elsewhere)
    await page.waitForTimeout(700);
    await idle();
    s = await state();
    check(s.waits.length === 0, `${label} ${id}: with every input given no cell waits ${JSON.stringify(s.waits.map(w => w.cell + " → " + w.text))}`);
    check(s.refused.length === 0, `${label} ${id}: and nothing is refused ${JSON.stringify(s.refused)}`);
    if (shows[id]) { const got = await hint(shows[id][0]); check(got != null && shows[id][1].test(got), `${label} ${id}: ${shows[id][0]} is shown (${got}; shown: ${await page.evaluate(() => [...document.querySelectorAll(".hint .hn")].map(h => h.dataset.p + "=" + h.textContent.slice(0, 30)).join(" | "))})`); }
    check(errors.length === 0, `${label} ${id}: nothing throws ${JSON.stringify(errors)}`);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/waiting-${id}-${label}.png` });
  }
  if (!only || only === "-") {
    // ---- a notebook of its own: an input whose set's start is a value of it (`> 0`
    // starts at 1, taken), and one whose is not (a text matching a pattern: none is
    // given until one is typed)
    await page.click("#reset"); await page.waitForTimeout(500); await idle();
    if (phone) { await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click(); await page.waitForTimeout(300); }
    const ta = page.locator(".cell .cm-content").first();
    await ta.fill("low: Int32: > 0;\ncode: Str: r\"[A-Z]{3}\";\nShape: { w: Int32, h: Int32, area: w * h }");
    await page.waitForTimeout(900); await idle();
    await page.evaluate(() => document.querySelector("#addcell").click());
    await page.locator(".cell .cm-content").last().fill("pair: { code, low, twice: low * 2 }");
    await page.waitForTimeout(900); await idle();
    let s = await state();
    const w = s.waits.find(w => w.cell.startsWith("pair"));
    check(!!w && w.names.join() === "code", `${label}: a cell waits for the input not given a value of its set (${JSON.stringify(s.waits)})`);
    check(s.refused.some(r => r.startsWith("code: ")) && !s.refused.some(r => r.startsWith("low: ")), `${label}: it says why beside its editor (${JSON.stringify(s.refused)})`);
    check(s.waits.length === 1, `${label}: an input and a definition do not wait (${JSON.stringify(s.waits)})`);
    // the name in the waiting cell goes to the input's control
    await press(page.locator(".cell .waitin[data-in=code]").first());
    await page.waitForTimeout(700);
    check(await page.evaluate(() => { const r = document.querySelector('#cells .row.inp[data-p="code"]').getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && document.activeElement?.closest(".row.inp")?.dataset.p === "code"; }), `${label}: the input named in a waiting cell is a button that goes to its control`);
    // typed as a phone's keyboard types: a composition, then its text
    const cdp = await ctx.newCDPSession(page);
    await cdp.send("Input.imeSetComposition", { text: "AB", selectionStart: 2, selectionEnd: 2 });
    await cdp.send("Input.imeSetComposition", { text: "ABC", selectionStart: 3, selectionEnd: 3 });
    await cdp.send("Input.insertText", { text: "ABC" });
    await page.waitForTimeout(700); await idle();
    s = await state();
    check(s.waits.length === 0 && s.refused.length === 0 && await hint("pair.twice") === "2", `${label}: typed as a composition, it is taken and nothing waits (${JSON.stringify(s.waits)} ${JSON.stringify(s.refused)} ${await hint("pair.twice")})`);
    const box = row("low").locator("input.v").first();
    await press(box); await box.fill(""); await page.keyboard.type("7", { delay: 15 });
    await page.waitForTimeout(700); await idle();
    s = await state();
    check(s.waits.length === 0 && s.refused.length === 0 && await hint("pair.twice") === "14", `${label}: the other given, it follows (${JSON.stringify(s.waits)} ${JSON.stringify(s.refused)} ${await hint("pair.twice")})`);
    // the page opened again (a phone does it often): the controls are there, with what was
    // typed into them, and nothing waits
    await page.reload(); await page.waitForSelector(".cell"); await page.waitForTimeout(800); await idle();
    s = await state();
    const typedBack = await page.evaluate(() => [...document.querySelectorAll("#cells .row.inp")].map(r => r.dataset.p + "=" + r.querySelector("input.v").value).join());
    check(typedBack === "low=7,code=ABC", `${label}: the page opened again has its inputs and what was typed (${typedBack})`);
    check(s.waits.length === 0 && s.refused.length === 0 && await hint("pair.twice") === "14", `${label}: and nothing waits (${JSON.stringify(s.waits)} ${JSON.stringify(s.refused)})`);
    // a new notebook starts without them
    await page.click("#reset"); await page.waitForTimeout(500); await idle();
    await page.locator(".cell .cm-content").first().fill("low: Int32: > 0;\npair: { low }");
    await page.waitForTimeout(900); await idle();
    check(await row("low").locator("input.v").inputValue() === "1", `${label}: a new notebook's inputs start where their sets start`);
    check(errors.length === 0, `${label}: nothing throws ${JSON.stringify(errors)}`);
  }
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
