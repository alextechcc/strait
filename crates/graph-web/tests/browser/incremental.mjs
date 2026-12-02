// Input edits must use the persistent compiled graph, without compiling the notebook.
// PLAYWRIGHT=/path/to/playwright-core node .../incremental.mjs http://127.0.0.1:8859
import { createRequire } from "node:module";
import assert from "node:assert/strict";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8859";
const browser = await chromium.launch({ executablePath:process.env.CHROMIUM || "/usr/bin/chromium" });
try {
  for (const width of [1300, 390]) {
    const context = await browser.newContext({ viewport:{ width, height:900 } });
    const page = await context.newPage(), errors = [], requests = [], runs = [];
    page.on("pageerror", e => errors.push(e.message));
    page.on("dialog", d => d.accept());
    page.on("request", r => { if (new URL(r.url()).pathname.startsWith("/api/")) requests.push(r); });
    page.on("response", async r => { if (new URL(r.url()).pathname === "/api/runner") runs.push(await r.json()); });
    const idle = async () => {
      await page.waitForFunction(() => document.getElementById("busy").hidden);
      await page.waitForTimeout(250);
      await page.waitForFunction(() => document.getElementById("busy").hidden);
    };
    await page.goto(base);
    await page.waitForSelector(".cell .cm-content");
    await page.selectOption("#examples", "error-sets");
    await page.waitForFunction(() => document.getElementById("rnstate").textContent.includes("built in"));
    await idle();
    await page.evaluate(() => document.getElementById("rnopen").click());
    const input = page.locator('#apexports .ap-in[data-p="port_text"] :is(input, textarea)');
    const output = page.locator('#apexports .ap-out[data-x="PortParser"][data-o="result"] .viewsrc');
    const built = runs.at(-1).cell;
    for (const [value, expected] of [["8080", "8080"], ["hello", "NotInteger"], ["70000", "70000"], ["", "EmptyInput"], ["-1", "-1"], ["443", "443"]]) {
      const start = requests.length, before = runs.length, time = performance.now();
      await input.fill(value);
      await page.waitForFunction(expected => document.querySelector('#apexports .ap-out[data-x="PortParser"][data-o="result"] .viewsrc')?.textContent.includes(expected), expected);
      await idle();
      assert.equal(runs.length, before + 1, "one update per changed input");
      const edit = requests.slice(start);
      assert.deepEqual(edit.map(r => new URL(r.url()).pathname), ["/api/runner"]);
      const data = new URLSearchParams(edit[0].postData());
      assert(data.has("run") && !data.has("given") && !data.has("flow"), "an input edit must not ask the evaluator");
      assert.equal(runs.at(-1).flow, undefined);
      assert.equal(runs.at(-1).cell, built, "the same compiled graph is reused");
      assert.equal(runs.at(-1).run.ok, true);
      // Every step of PortParser reads `port_text`, its only input: the test `text == ""`
      // (a step the compiler names `s…`), the parse `input_.int`, and `result`. So each is
      // forgotten and worked out again when it is read (book: rust/structs-rust-runs.md). The
      // empty text is answered by the first test alone: its parse is never read.
      const ran = Object.values(runs.at(-1).run.ran).flat().map(n => /^s\d+$/.test(n) ? "is-empty" : n);
      assert.deepEqual(ran, value === "" ? ["is-empty", "result"] : ["is-empty", "int", "result"]);
      console.log(`${width}px ${JSON.stringify(value)} => ${await output.textContent()} (update + verification ${Math.round(performance.now()-time)} ms)`);
    }
    // Re-offering the same value sends no work, and a late answer cannot replace a newer edit.
    const before = requests.length;
    await input.dispatchEvent("change"); await page.waitForTimeout(100);
    assert.equal(requests.length, before);
    await page.route("**/api/runner", async route => {
      const response = await route.fetch();
      await new Promise(resolve => setTimeout(resolve, 150));
      await route.fulfill({ response });
    });
    await input.fill("111"); await page.waitForTimeout(40);
    await input.fill("222"); await page.waitForTimeout(40);
    await input.fill("6543");
    await page.waitForFunction(() => document.querySelector('#apexports .ap-out[data-o="result"] .viewsrc')?.textContent.trim() === "6543");
    await idle(); assert.equal((await output.textContent()).trim(), "6543");
    await page.unroute("**/api/runner");
    assert.deepEqual(errors, []);
    // Source edits rebuild the graph, then independent inputs invalidate independent outputs.
    await page.click("#reset"); await idle();
    // (on a phone the Application tab is in front of the notebook: back to its cells)
    if (width < 600) { await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click(); await page.waitForTimeout(300); }
    const source = 'a: Int32; b: Int32; Pair: { a, b, first: f"a={a}", second: f"b={b}" }; Pair.build.visible: true;';
    await page.locator(".cell .cm-content").first().fill(source);
    await page.waitForFunction(() => document.querySelector('#apexports .ap-out[data-x="Pair"]'));
    await idle();
    await page.evaluate(() => document.getElementById("rnopen").click());
    const a = page.locator('#apexports .ap-in[data-p="a"] input');
    const b = page.locator('#apexports .ap-in[data-p="b"] input');
    await a.fill("3"); await b.fill("5"); await idle();
    const start = requests.length;
    await a.fill("4");
    await page.waitForFunction(() => document.querySelector('#apexports .ap-out[data-o="first"] .viewsrc')?.textContent.includes("a=4"));
    await idle();
    assert.deepEqual(Object.values(runs.at(-1).run.ran).flat(), ["first"], "only the output reading the changed input is recomputed");
    assert.deepEqual(requests.slice(start).map(r => new URL(r.url()).pathname), ["/api/runner"]);
    assert((await page.locator('#apexports .ap-out[data-o="second"] .viewsrc').textContent()).includes("b=5"));
    assert.deepEqual(errors, []);
    console.log(`${width}px: unchanged input does no work; rapid edits keep the latest value; only dependent outputs recompute`);
    await context.close();
  }
} finally { await browser.close(); }
