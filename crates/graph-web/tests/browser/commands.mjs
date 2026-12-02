// The page's commands (`html.graph`'s `Insertion`, `Removal`, `Move`, `TextChange`,
// `AttributeChange`, `FadeOut`, `ClassAddition`, `DelayedRemoval`), carried out by
// `graph-patch.js` in a real browser (headless Chromium, playwright-core). Run a local
// server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/commands.mjs http://127.0.0.1:8799
//
// The commands are written as the host sends them (`graph_html::patch::CommandsJson`). It
// checks that each command does what it says, that a moved element keeps what was typed
// into it and its focus, that a leaving element is found by nothing and holds no place (so a
// quick re-add of its key does not meet it) and goes once its time is up, and that a
// `graph-patch` message is carried out where its `target` says.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const page = await browser.newPage();
page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
await page.setContent(`<!doctype html><html><body><div id="app"></div></body></html>`);
await page.addScriptTag({ url: `${base}/assets/graph-patch.js` });

// Carries out `commands` in `#app`, and answers what is shown there (leaving elements marked).
const run = (commands) => page.evaluate((cs) => {
  const app = document.getElementById("app");
  window.GraphPatch.apply(app, cs);
  return app.innerHTML;
}, commands);
const shown = () => page.evaluate(() => document.getElementById("app").innerHTML);
const P = (n) => ({ place: n });
const K = (k) => ({ key: String(k) });
const row = (k, text) => `<li data-key="${k}"><input type="checkbox"><span>${text}</span></li>`;

// the first page: one Insert of the whole page
let html = await run([{ command: "Insertion", at: [P(0)], html: `<div><h1>Todos</h1><span class="count">2 left</span><ul>${row(1, "milk")}${row(2, "eggs")}</ul></div>` }]);
check(html === `<div><h1>Todos</h1><span class="count">2 left</span><ul>${row(1, "milk")}${row(2, "eggs")}</ul></div>`, "the first page is put in whole");

// TextChange: the text node at a place
html = await run([{ command: "TextChange", at: [P(0), P(1), P(0)], text: "1 left" }]);
check(html.includes(`<span class="count">1 left</span>`), "SetText changes the text at its path");

// AttributeChange: a text, true (written alone), false (gone); a checkbox's ticked state follows
await run([{ command: "AttributeChange", at: [P(0), P(2), K(1), P(0)], name: "checked", value: true }]);
let ticked = await page.evaluate(() => document.querySelector('[data-key="1"] input').checked);
check(ticked, "AttributeChange `checked: true` ticks the box (the property, not only the attribute)");
html = await run([{ command: "AttributeChange", at: [P(0), P(2), K(1)], name: "class", value: "done" }]);
check(html.includes(`<li data-key="1" class="done">`), "SetAttribute sets a text value");
await run([{ command: "AttributeChange", at: [P(0), P(2), K(1), P(0)], name: "checked", value: false }]);
ticked = await page.evaluate(() => document.querySelector('[data-key="1"] input').checked);
check(!ticked, "AttributeChange `false` takes the attribute away (and unticks the box)");

// Insert at a place among keyed rows, then find it by its key
await run([{ command: "Insertion", at: [P(0), P(2), P(1)], html: row(3, "tea") }]);
html = await run([{ command: "TextChange", at: [P(0), P(2), K(3), P(1), P(0)], text: "green tea" }]);
check(html.includes(`<ul><li data-key="1" class="done"><input type="checkbox"><span>milk</span></li>${row(3, "green tea")}${row(2, "eggs")}</ul>`), "Insert puts a row at its place; a later command finds it by its key");

// Move: the element itself moves, with what was typed into it and its focus
await page.evaluate(() => {
  const box = document.querySelector('[data-key="2"] input');
  box.type = "text";
  box.value = "typed";
  box.focus();
});
await run([{ command: "Move", at: [P(0), P(2), K(2)], place: 0 }]);
const moved = await page.evaluate(() => {
  const ul = document.querySelector("#app ul");
  const first = ul.children[0];
  return { key: first.getAttribute("data-key"), value: first.querySelector("input").value, focused: document.activeElement === first.querySelector("input") };
});
check(moved.key === "2" && moved.value === "typed" && moved.focused, "Move moves the element itself: what was typed into it and its focus go with it");

// an element known by its id (no other key)
await run([{ command: "Insertion", at: [P(0), P(3)], html: `<p id="note">hi</p>` }]);
html = await run([{ command: "TextChange", at: [P(0), K("note"), P(0)], text: "bye" }]);
check(html.includes(`<p id="note">bye</p>`), "an element with an id and no key is found by its id");

// Removal
html = await run([{ command: "Removal", at: [P(0), K("note")] }]);
check(!html.includes("note"), "Remove takes the node out");

// FadeOut: the row leaves; while it fades a new row with its key is put in, and the
// commands after it do not meet the leaving one
await run([
  { command: "FadeOut", at: [P(0), P(2), K(3)], ms: 300 },
  // places count only what has not left: row 1 is at place 1 now
  { command: "TextChange", at: [P(0), P(2), P(1), P(1), P(0)], text: "milk!" },
  { command: "Insertion", at: [P(0), P(2), P(2)], html: row(3, "tea again") },
  { command: "TextChange", at: [P(0), P(2), K(3), P(1), P(0)], text: "tea, again" },
]);
let state = await page.evaluate(() => [...document.querySelectorAll("#app ul > li")].map((li) => ({
  key: li.getAttribute("data-key"), text: li.querySelector("span").textContent, leaving: li.hasAttribute("data-leaving"),
  opacity: getComputedStyle(li).opacity,
})));
check(state.length === 4 && state.filter((r) => r.leaving).length === 1 && state.find((r) => r.leaving).text === "green tea",
  "FadeOut: the leaving row is still seen while it fades");
check(state.find((r) => r.key === "1").text === "milk!", "a leaving row holds no place: places after it count without it");
check(state.find((r) => r.key === "3" && !r.leaving)?.text === "tea, again", "a row put in again with the key of a leaving one is found by that key, not the leaving one");
await page.waitForTimeout(450);
state = await page.evaluate(() => [...document.querySelectorAll("#app ul > li")].map((li) => li.getAttribute("data-key") + ":" + li.querySelector("span").textContent));
check(JSON.stringify(state) === JSON.stringify(["2:eggs", "1:milk!", "3:tea, again"]), "once its time is up the faded row is gone: " + JSON.stringify(state));

// AddClass then DelayedRemoval: a transition of the page's own
await run([
  { command: "ClassAddition", at: [P(0), P(2), K(2)], name: "leaving-now" },
  { command: "DelayedRemoval", at: [P(0), P(2), K(2)], ms: 200 },
]);
let leaving = await page.evaluate(() => {
  const li = document.querySelector('[data-key="2"]');
  return li && li.classList.contains("leaving-now") && li.hasAttribute("data-leaving");
});
check(leaving, "AddClass gives the leaving row its class; RemoveAfter keeps it until its time");
let refused = await page.evaluate(() => {
  try { window.GraphPatch.apply(document.getElementById("app"), [{ command: "Removal", at: [{ place: 0 }, { place: 2 }, { key: "2" }] }]); return false; } catch (e) { return true; }
});
check(refused, "no command finds an element that has left");
await page.waitForTimeout(350);
check(await page.evaluate(() => !document.querySelector('[data-key="2"]')), "RemoveAfter takes it out after its time");

// a `graph-patch` message is carried out where its target says
await page.evaluate(() => document.dispatchEvent(new CustomEvent("graph-patch", { detail: {
  target: "#app", changes: [{ command: "TextChange", at: [{ place: 0 }, { place: 0 }, { place: 0 }], text: "Shopping" }],
} })));
check((await shown()).includes("<h1>Shopping</h1>"), "a `graph-patch` message is carried out in its target");

await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
