// A scripted browser scenario of the Assistant panel's picker (headless Chromium,
// playwright-core). Not a cargo test: it needs a browser, and a server whose assistant.toml
// sets Codex up. Nothing is sent to a model: the chat request is answered here.
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/assistant.mjs http://127.0.0.1:8797
//
// It checks that
// - the panel offers the providers, the models of the one picked and their thinking levels;
// - what is picked is remembered by the browser (after a reload);
// - a message is sent with the picked provider, model and effort, and a follow-up with the
//   Codex thread the first answer gave; "clear" forgets the thread;
// - the picker fits a phone's width.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8797";

let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const THREAD = "01a207fd-3617-75b2-adf3-e64e1bfa1761";

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1280, height: 900 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  page.on("dialog", d => d.type() === "beforeunload" ? d.accept() : d.dismiss());  // (leaving with unsaved changes: go)
  // ASSISTANT_JS=<file>: serve that assistant.js (to try a change without a new build)
  if (process.env.ASSISTANT_JS) await page.route("**/assistant.js", r => r.fulfill({ contentType: "text/javascript", body: require("node:fs").readFileSync(process.env.ASSISTANT_JS, "utf8") }));
  page.on("pageerror", e => console.log(`${label}: page error: ${e.message}`));
  // the chat: answered here (a turn whose events say done, with a thread)
  const sent = [];
  let turn = 100;
  await page.route("**/api/assistant/chat", async r => {
    sent.push(JSON.parse(r.request().postData()));
    turn++;
    await r.fulfill({ contentType: "application/json", body: JSON.stringify({ turn }) });
  });
  // no earlier turn of this session to pick up
  await page.route("**/api/assistant/turn", r => r.fulfill({ contentType: "application/json", body: '{"turn":null}' }));
  await page.route("**/api/assistant/events*", r => r.fulfill({
    contentType: "text/event-stream",
    body: `id: 1\nevent: text\ndata: {"text":"ok"}\n\nid: 2\nevent: done\ndata: ${JSON.stringify({ reason: "answered", text: "ok", history: "ok", thread: THREAD })}\n\n`,
  }));
  await page.goto(base + "/");
  await page.waitForTimeout(800);
  await page.selectOption("#panels", "assistant");
  await page.waitForSelector("#asstprov", { state: "attached" });
  await page.waitForTimeout(800);
  const opts = sel => page.$$eval(sel + " option", os => os.map(o => o.value));
  const provs = await opts("#asstprov");
  check(provs.includes("local") && provs.includes("codex"), `${label}: providers ${provs}`);
  await page.selectOption("#asstprov", "codex");
  await page.waitForTimeout(300);
  const models = await opts("#asstmodel");
  check(models.length >= 2, `${label}: Codex's models ${models.slice(0, 4)}…`);
  const second = models[1];
  await page.selectOption("#asstmodel", second);
  await page.waitForTimeout(200);
  const efforts = await opts("#asstfx");
  check(efforts.includes("low") && efforts.includes("high"), `${label}: thinking levels ${efforts}`);
  await page.selectOption("#asstfx", "high");
  await page.reload();
  await page.waitForTimeout(800);
  await page.selectOption("#panels", "assistant").catch(() => {});
  await page.waitForTimeout(800);
  const kept = await page.evaluate(() => window.graphAssistant.choice);
  check(kept.provider === "codex" && kept.model === second && kept.effort === "high", `${label}: remembered ${JSON.stringify(kept)}`);
  const status = await page.textContent("#asststate");
  check(/Codex|ready/.test(status), `${label}: status "${status}"`);
  // fits the width
  const wide = await page.$eval("#asstpick", e => e.scrollWidth <= e.clientWidth + 1);
  check(wide, `${label}: the picker fits`);
  // a message, then a follow-up in the thread; clear forgets it
  await page.evaluate(() => window.graphAssistant.send("first"));
  await page.waitForTimeout(500);
  await page.evaluate(() => window.graphAssistant.send("second"));
  await page.waitForTimeout(500);
  check(sent[0] && sent[0].options.provider === "codex" && sent[0].options.model === second && sent[0].options.effort === "high" && sent[0].thread === null, `${label}: the first message: ${JSON.stringify(sent[0] && { options: sent[0].options, thread: sent[0].thread })}`);
  check(sent[1] && sent[1].thread === THREAD, `${label}: the follow-up continues the thread`);
  await page.click("#asstclear");
  await page.evaluate(() => window.graphAssistant.send("third"));
  await page.waitForTimeout(500);
  check(sent[2] && sent[2].thread === null, `${label}: after clear, a new thread`);
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all ok");
process.exit(failed ? 1 : 0);
