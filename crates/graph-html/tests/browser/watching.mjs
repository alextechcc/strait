// A page app whose Rust is generated (`graph!` on `crates/graph/tests/programs/events/
// watching.graph`, `crates/graph/examples/watching_page.rs`), served by `graph_html::serve`,
// in headless Chromium (playwright-core). Start the example, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-html/tests/browser/watching.mjs http://127.0.0.1:8080
//
// - the page arrives when the browser connects, with the watch's first look in it;
// - a click on `warmer` (its path is in LISTEN) is sent as { at, type, fields } and changes
//   the room's text; the third makes the room too hot, which `alerts` counts;
// - `changes` shows the temperature before and now;
// - a second browser gets the page as it is now, and both are sent what changes after.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8080";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
const errors = [];
const page = await browser.newPage();
page.on("pageerror", (e) => errors.push(String(e)));
const posted = [];
page.on("request", (r) => { if (r.method() === "POST") posted.push(r.postData()); });
const text = (p, n) => p.evaluate((n) => document.querySelectorAll("#page p")[n].textContent, n);
const waitText = (p, n, want) => p.waitForFunction(([n, want]) => { const e = document.querySelectorAll("#page p")[n]; return e && e.textContent === want; }, [n, want], { timeout: 5000 });

await page.goto(base + "/");
const warmer = page.locator('[data-at="warmer"]');
await warmer.waitFor({ timeout: 5000 });
check((await text(page, 0)) === "20° warmercooler", "the page arrives when the browser connects");
check((await text(page, 2)) === "was nothing, now 20", "with the watch's first look in it");

await warmer.click();
await waitText(page, 0, "21° warmercooler");
check(true, "a click on warmer changes the room's text");
check(posted.some((p) => p && JSON.parse(p).type === "Click" && JSON.stringify(JSON.parse(p).at) === '["warmer"]'), "the click is sent as { at, type, fields }");
await waitText(page, 2, "was 20, now 21");
check(true, "changes shows the temperature before and now");

await warmer.click();
await warmer.click();
await waitText(page, 1, "too hot 1 times");
check((await text(page, 0)) === "23° warmercooler", "the third click makes the room too hot, which alerts counts");

const other = await browser.newPage();
other.on("pageerror", (e) => errors.push(String(e)));
await other.goto(base + "/");
await other.locator('[data-at="cooler"]').waitFor({ timeout: 5000 });
check((await text(other, 0)) === "23° warmercooler" && (await text(other, 1)) === "too hot 1 times" && (await text(other, 2)) === "was 22, now 23", "a second browser gets the page as it is now");

await other.locator('[data-at="cooler"]').click();
await waitText(page, 0, "22° warmercooler");
await waitText(other, 0, "22° warmercooler");
check(true, "both browsers are sent what changes after");

check(errors.length === 0, "nothing throws" + (errors.length ? ": " + errors.join("; ") : ""));
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
