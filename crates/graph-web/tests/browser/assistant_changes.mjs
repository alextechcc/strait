// The Assistant panel makes the model's changes at once: no Accept, no Reject (headless
// Chromium, playwright-core). Nothing is sent to a model, and the server needs no
// assistant set up: the chat and its events are answered here.
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/assistant_changes.mjs http://127.0.0.1:8797
//
// It checks that
// - an edit, a new cell and a deletion the turn's events carry are in the notebook as soon
//   as they arrive, with nothing to accept;
// - each shows as one folded line ("edited cell 1 (+2 −1)"), and opened shows its diff;
// - "undo this change" puts the cell back (an edit), takes it out (a new cell) or puts it
//   back in its place (a deletion), and says "undone";
// - the same events read again (the page loaded again) change nothing a second time;
// - a cell the assistant added and then took out again in the same answer is gone.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8797";

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const stream = evs => evs.map(([ev, d], k) => `id: ${k + 1}\nevent: ${ev}\ndata: ${JSON.stringify(d)}\n\n`).join("");

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1280, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  let turn = 200, events = [], kept = null;
  await page.route("**/api/assistant/chat", r => { turn++; kept = turn; return r.fulfill({ contentType: "application/json", body: JSON.stringify({ turn }) }); });
  await page.route("**/api/assistant/turn", r => r.fulfill({ contentType: "application/json", body: JSON.stringify({ turn: kept }) }));
  await page.route("**/api/assistant/events*", r => r.fulfill({ contentType: "text/event-stream", body: stream(events) }));
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  // a notebook of three cells
  await page.click("#reset").catch(() => {});
  await page.waitForTimeout(600);
  await page.locator(".cell .cm-content").first().fill("x: 1;");
  await page.waitForTimeout(900);
  await page.selectOption("#panels", "assistant");
  await page.waitForSelector("#asstin", { state: "attached" });
  await page.waitForTimeout(800);
  const cells = () => page.evaluate(() => window.graphAssistant.cells().map(c => c.code));
  const ids = () => page.evaluate(() => window.graphAssistant.cells().map(c => c.id));
  const c1 = (await ids())[0];
  const done = ["done", { reason: "answered", text: "Done.", history: "Done." }];
  const ok = { ok: true, errors: [], results: [] };

  // an edit and a new cell: made at once
  events = [
    ["proposal", { pid: "p1", kind: "edit", cell_id: c1, after_id: "", text: "x: 1;\ny: 2;\nz: 3;", why: "adds y and z", old_text: "x: 1;", check: ok }],
    ["proposal", { pid: "p2", kind: "new", cell_id: "new1", after_id: c1, text: "x + y", why: "shows the sum", old_text: null, check: ok }],
    done,
  ];
  await page.evaluate(() => window.graphAssistant.send("add y and z"));
  await page.waitForTimeout(1500);
  let now = await cells();
  check(now[0] === "x: 1;\ny: 2;\nz: 3;" && now[1] === "x + y", `${label}: the edit and the new cell are in the notebook at once (${JSON.stringify(now)})`);
  check(await page.locator("#asstlog button", { hasText: /^(Accept|Reject|accept all)$/ }).count() === 0, `${label}: nothing to accept or reject`);
  const props = page.locator("#asstlog details.asst-prop");
  const lines = () => props.locator("summary").allInnerTexts();
  check(JSON.stringify(await lines()) === JSON.stringify(["edited cell 1 (+2)", "added a cell after cell 1 (+1)"]), `${label}: each change is one line (${JSON.stringify(await lines())})`);
  check(await props.evaluateAll(ds => ds.every(d => !d.open)), `${label}: folded until opened`);
  await props.first().locator("summary").click();
  check(await props.first().locator(".asst-diff .add").count() === 2 && await props.first().locator(".undo").isVisible(), `${label}: opened, it shows the diff and its undo`);

  // read again from the start (the page loaded again): nothing is made twice
  await page.reload(); await page.waitForTimeout(1200);
  await page.selectOption("#panels", "assistant").catch(() => {});
  await page.waitForTimeout(1500);
  now = await cells();
  check(now.length === 2 && now[0] === "x: 1;\ny: 2;\nz: 3;" && now[1] === "x + y", `${label}: read again, the changes are not made twice (${JSON.stringify(now)})`);

  // undo of the edit, then of the new cell
  await props.first().locator("summary").click();
  await props.first().locator(".undo").click(); await page.waitForTimeout(700);
  now = await cells();
  check(now[0] === "x: 1;" && now[1] === "x + y", `${label}: undo puts the cell back as it was (${JSON.stringify(now)})`);
  check((await lines())[0] === "edited cell 1 (+2) · undone", `${label}: and the line says so (${(await lines())[0]})`);
  await props.nth(1).locator("summary").click();
  await props.nth(1).locator(".undo").click(); await page.waitForTimeout(700);
  now = await cells();
  check(now.length === 1 && now[0] === "x: 1;", `${label}: undo takes a new cell out again (${JSON.stringify(now)})`);

  // a deletion, and its undo; a cell added and taken out again in the same answer
  events = [
    ["proposal", { pid: "p1", kind: "new", cell_id: "new1", after_id: "", text: "tmp: 0;", why: "a try", old_text: null, check: ok }],
    ["proposal_withdrawn", { pid: "p1" }],
    ["proposal", { pid: "p2", kind: "new", cell_id: "new2", after_id: "", text: "w: 9;", why: "adds w", old_text: null, check: ok }],
    ["proposal", { pid: "p3", kind: "delete", cell_id: c1, after_id: "", text: "", why: "x is not needed", old_text: "x: 1;", check: ok }],
    done,
  ];
  await page.evaluate(() => window.graphAssistant.send("replace x by w"));
  await page.waitForTimeout(1500);
  now = await cells();
  check(JSON.stringify(now) === JSON.stringify(["w: 9;"]), `${label}: a deletion is made at once, and a cell taken out again is gone (${JSON.stringify(now)})`);
  const last = await lines();
  check(last.includes("deleted cell 1 (−1)") && last.some(l => l.endsWith("taken out again by the assistant")), `${label}: their lines (${JSON.stringify(last.slice(-3))})`);
  const del = page.locator("#asstlog details.asst-prop", { hasText: "deleted cell 1" });
  await del.locator("summary").click();
  await del.locator(".undo").click(); await page.waitForTimeout(700);
  now = await cells();
  check(JSON.stringify(now) === JSON.stringify(["x: 1;", "w: 9;"]), `${label}: undo puts a deleted cell back in its place (${JSON.stringify(now)})`);
  check(errors.length === 0, `${label}: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all ok");
process.exit(failed ? 1 : 0);
