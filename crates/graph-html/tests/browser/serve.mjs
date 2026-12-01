// A page app whose Rust is generated (`graph!` on `crates/graph/tests/programs/events/page.graph`,
// `crates/graph/examples/page_app.rs`, with the user's own `Outputs`), served by
// `graph_html::serve_with`, in headless Chromium (playwright-core). Start the example
// (`cargo run -p graph --example page_app -- 127.0.0.1:8080`), then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-html/tests/browser/serve.mjs http://127.0.0.1:8080
//
// - the page arrives when the browser connects (the program's answer to `connected`);
// - a click on the counter's button is listened for (its path is in LISTEN) and changes its
//   text;
// - a key other than Enter in the title box never leaves the browser; Enter adds a row;
// - ticking a row's box sets its `checked`; its remove button takes it out;
// - a second browser gets the page as it is now; nothing throws.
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

await page.goto(base + "/");
const plus = page.locator('[data-at="counter.plus"]');
await plus.waitFor({ timeout: 5000 });
check((await plus.textContent()) === "0", "the page arrives when the browser connects");

await plus.click();
await page.waitForFunction(() => document.querySelector('[data-at="counter.plus"]').textContent === "1", null, { timeout: 5000 });
check(true, "a click on the counter changes its text");
check(posted.some((p) => p && JSON.parse(p).type === "Click" && JSON.stringify(JSON.parse(p).at) === '["counter","plus"]'), "the click is sent as { at, type, fields }");

const box = page.locator('[data-at="title_box"]');
const before = posted.length;
await box.press("a");
await page.waitForTimeout(200);
check(posted.length === before, "another key never leaves the browser");
await box.fill("milk");
await box.press("Enter");
const row = page.locator("li");
await row.first().waitFor({ timeout: 5000 });
const sent = JSON.parse(posted[posted.length - 1]);
check(sent.type === "KeyDown" && sent.fields.key === "Enter" && sent.fields["target.value"] === "milk" && Object.keys(sent.fields).length === 2, "Enter is sent with only the fields read");
check((await row.count()) === 1 && (await row.first().textContent()).includes("milk"), "Enter adds a row");

const done = page.locator("li input[type=checkbox]");
await done.click();
await page.waitForFunction(() => document.querySelector("li input[type=checkbox]").hasAttribute("checked"), null, { timeout: 5000 });
check(true, "ticking a row's box sets its checked");

const other = await browser.newPage();
await other.goto(base + "/");
await other.locator("li").first().waitFor({ timeout: 5000 });
check((await other.locator('[data-at="counter.plus"]').textContent()) === "1" && (await other.locator("li input[checked]").count()) === 1, "a second browser gets the page as it is now");

await page.locator("li button").click();
await page.waitForFunction(() => document.querySelectorAll("li").length === 0, null, { timeout: 5000 });
check(true, "the remove button takes the row out");
await other.waitForFunction(() => document.querySelectorAll("li").length === 0, null, { timeout: 5000 });
check(true, "the other browser is sent the same commands");

check(errors.length === 0, "nothing throws" + (errors.length ? ": " + errors.join("; ") : ""));
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
