// The Runner tab, the inputs' controls at their cells and the runner's strip, in a browser
// (headless Chromium, playwright-core). The server builds and runs Rust for this (in
// bubblewrap): it needs `bwrap`, a Rust toolchain and the registry's crates on the machine.
// Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/runner.mjs http://127.0.0.1:8799
//
// It checks that
// - the Runner tab is not open at first; the Panels menu and the strip's "Runner ↗" open it;
// - a plain program: the strip says "3 inputs · no state kept", the tab says "Inputs from the
//   notebook · no state kept" with "Keep state…" (the kinds that do not fit greyed, with
//   their reason); each input has its control at the cell that declares it and a row in the
//   tab, and the two are one store (editing one sets the other); outputs show their values,
//   and a line goes from each output to the inputs it reads;
// - a value outside an input's set cannot be given: a range of few values is a pick, a
//   bound is kept (`> 0`: -5 becomes 1), a condition no widget shows (`% 2 == 0`) is checked
//   live and not used (the last good value stays), a text not matching its pattern is not used;
// - `comments: [{ author: in users, words: Str }; _]`: the author is a pick of the users given
//   now; a comment whose author is no user any more is refused at `comments[0].author`, on
//   every view; and "every comment by the same user" (`user: author`) shows the user, not
//   editable;
// - the sensor is supplied by Steps: Step, Step ×10, a table of the last steps, the kept
//   fields read-only after the first step, Reset;
// - the counter is supplied by Messages: Send, the model, undo last, replay to here;
// - the Rust is under a closed curtain, read-only; Edit makes it Custom; picking a kind puts
//   it aside ("Custom (restore)" brings it back); "Back to the generated cell";
// - at a phone's width: one column, no lines; a tap on an output lights the inputs it reads;
// - the counter's `Count` (a set: it narrows `now`) is no input, and `was` has its set's
//   editor; the sensor's `alarm` has its control at its cell, which asks no question of it;
// - on a desktop of medium width the tab, opened, is in two columns with its lines;
// - nothing throws. `SHOTS=dir` saves screenshots (desktop and phone, light and dark).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const shots = process.env.SHOTS;
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

const THERMO = 'tag Heat; tag Cool; tag Off;\nMode: Heat | Cool | Off;\ncelsius: Float64;\nmode: Mode;\nlevel: in 1..=5;\nthermo: { celsius, mode, level,\n    fahrenheit: celsius * 1.8 + 32.0,\n    on: match mode { Heat => celsius < 20.0, Cool => celsius > 25.0, Off => false },\n    boost: level * 10 };\n';
const COUNTER = "Count: 0..=999;\ntag Inc;\ntag Reset;\nstep: { was: Count, message: Inc | Reset,\n    now: Count: match message { Inc => [was + 1, 999].min, Reset => 0 } };\nexport step;\n";

for (const [label, viewport, scheme] of [["desktop", { width: 1900, height: 1100 }, "light"], ["phone", { width: 390, height: 844 }, "dark"]]) {
  const phone = label === "phone";
  const ctx = await browser.newContext({ viewport, colorScheme: scheme, hasTouch: phone });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
  // (the layout kept from a visit before is not this test's)
  await page.evaluate(() => { for (const k of Object.keys(localStorage)) if (k.startsWith("graph.dockview")) localStorage.removeItem(k); });
  await page.reload(); await page.waitForSelector(".cell textarea");
  await page.click("#reset"); await page.waitForTimeout(800);
  const until = async (f, ms = 30000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(150); } return false; };
  const cellRow = p => page.locator(`#cells .row.inp[data-p="${p}"]`);
  const tabRow = p => page.locator(`#rpins .row.inp[data-p="${p}"]`);
  const outV = (s, o) => page.locator(`.rp-out[data-s="${s}"][data-o="${o}"] .rp-v`).textContent();
  const tabOpen = () => page.evaluate(() => [...document.querySelectorAll("#work .dv-tab")].some(t => /Runner/.test(t.textContent)));
  const toNotebook = async () => { if (phone) { await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click(); await page.waitForTimeout(300); } };
  const program = async text => { await toNotebook(); await page.locator(".cell textarea").first().fill(text); };
  const out = async () => ((await page.locator(".cell .out").first().innerText()) || "").trim();

  // ---- hidden at first; opened from the Panels menu and from the strip
  check(!(await tabOpen()), `${label}: the Runner tab is not open at first`);
  await page.selectOption("#panels", "runner"); await page.waitForTimeout(500);
  check(await tabOpen() && await page.locator("#rpsupply").isVisible(), `${label}: the Panels menu opens it`);
  await page.evaluate(() => [...document.querySelectorAll("#work .dv-tab")].find(t => /Runner/.test(t.textContent))?.querySelector(".dv-default-tab-action")?.click());
  await page.waitForTimeout(400);
  check(!(await tabOpen()), `${label}: and it closes`);
  await toNotebook();
  await page.click("#rnopen"); await page.waitForTimeout(500);
  check(await tabOpen(), `${label}: the strip's "Runner ↗" opens it`);

  // ---- a plain program
  await program(THERMO);
  check(await until(async () => /3 inputs · no state kept/.test(await page.textContent("#rnstrip"))), `${label}: the strip says what supplies the inputs (${await page.textContent("#rnstrip")})`);
  check(await until(async () => await cellRow("celsius").count() === 1 && await cellRow("level").count() === 1), `${label}: each input has its control at the cell that declares it`);
  check(JSON.stringify(await cellRow("level").locator("select option").allInnerTexts()) === JSON.stringify(["1", "2", "3", "4", "5"]), `${label}: a range of few values is a pick of them, and nothing else`);
  check(await cellRow("mode").locator("select option").allInnerTexts().then(o => o.join()) === "Heat,Cool,Off", `${label}: a choice of tags is a pick`);
  await cellRow("celsius").locator("input.vnum").fill("10"); await cellRow("celsius").locator("input.vnum").press("Enter");
  await page.click("#rnopen"); await page.waitForTimeout(400);
  check(await until(async () => await tabRow("celsius").locator("input.vnum").inputValue() === "10"), `${label}: the tab's view follows the cell's control`);
  check(/Inputs from the notebook · no state kept/.test(await page.textContent("#rpsupply")) && await page.locator("#rpkeep").count() === 1, `${label}: the tab says the notebook supplies the inputs, with "Keep state…"`);
  await page.click("#rpkeep");
  const kinds = await page.locator("#rpkinds .rp-kind").evaluateAll(ks => ks.map(k => [k.querySelector("button").textContent, k.querySelector("button").disabled, k.querySelector(".note").textContent]));
  check(kinds.length >= 2 && kinds.every(([, dis, why]) => dis && why.length > 5), `${label}: the kinds that do not fit are greyed, each with its reason (${kinds.map(k => k[0]).join()})`);
  await page.click("#rpkeep");
  check(await until(async () => /^50\b/.test(await outV("thermo", "fahrenheit")), 240000), `${label}: an output shows its value (${await outV("thermo", "fahrenheit")})`);
  await tabRow("level").locator("select").selectOption({ label: "3" });
  check(await until(async () => /^30\b/.test(await outV("thermo", "boost"))), `${label}: an input changed in the tab runs it again (${await outV("thermo", "boost")})`);
  await toNotebook();
  check(await until(async () => await cellRow("level").locator("select").evaluate(s => s.options[s.selectedIndex].text) === "3"), `${label}: and the cell's control follows the tab`);
  await page.click("#rnopen"); await page.waitForTimeout(500);
  const lines = await page.locator("#rplines path").count();
  if (phone) check(lines === 0, `${label}: no lines at a phone's width`);
  else check(lines >= 3, `${label}: lines from each output to the inputs it reads (${lines})`);
  await page.locator('.rp-out[data-s="thermo"][data-o="on"]').click();
  const lit = await page.locator("#rpins .rp-in.rp-lit").evaluateAll(rs => rs.map(r => r.dataset.p).sort().join());
  check(lit === "celsius,mode", `${label}: an output picked lights the inputs it reads (${lit})`);
  check(await page.locator("#rprust").evaluate(d => !d.open) && await page.locator("#rnta").evaluate(t => t.readOnly), `${label}: the Rust is under a closed curtain, read-only`);
  if (shots) await page.screenshot({ path: `${shots}/runner-plain-${label}-${scheme}.png` });

  // ---- a value outside the set cannot be given
  await program('low: Int32: > 0;\neven: Int32: % 2 == 0;\ncode: Str: r"[A-Z]{3}";\npair: { low, even, code, twice: low * 2 };\npair.twice');
  check(await until(async () => await cellRow("low").count() === 1 && await cellRow("even").count() === 1), `${label}: the inputs of a program with bounds`);
  const low = cellRow("low").locator("input.vnum");
  await low.fill("-5"); await page.waitForTimeout(400);
  check(/at least 1/.test(await cellRow("low").locator(".inmeta").innerText()), `${label}: a number below its bound is not taken while it is typed`);
  await low.press("Enter");
  check(await until(async () => await low.inputValue() === "1"), `${label}: left, it is brought within the bound (${await low.inputValue()})`);
  await low.fill("7"); await low.press("Enter");
  await cellRow("code").locator("input.vtext").fill("ab"); await page.waitForTimeout(600);
  check(/does not match/.test(await cellRow("code").locator(".inmeta").innerText()), `${label}: a text its pattern refuses is not used, with why`);
  await cellRow("code").locator("input.vtext").fill("ABC");
  await cellRow("even").locator("input.vnum").fill("4"); await cellRow("even").locator("input.vnum").press("Enter");
  check(await until(async () => /14$/.test(await out())), `${label}: the values in the set are taken (${await out()})`);
  // (a value checked live is used once the program has said it is in the set)
  await until(async () => await cellRow("even").locator(".inbox.checking").count() === 0);
  await cellRow("even").locator("input.vnum").fill("3"); await cellRow("even").locator("input.vnum").press("Enter");
  check(await until(async () => /not used: .*in use: 4/.test(await cellRow("even").locator(".inmeta").innerText())), `${label}: a condition no widget shows is checked live: not used, the last good value stays (${await cellRow("even").locator(".inmeta").innerText()})`);
  check(/14$/.test(await out()), `${label}: and the program still has the good one (${await out()})`);

  // ---- a choice said with another input
  await program("users: [Str; _];\ncomments: [{ author: in users, words: Str }; _];\ncount: comments.len;\ncount");
  check(await until(async () => await cellRow("users").count() === 1 && await cellRow("comments").count() === 1), `${label}: users and comments have their controls`);
  await cellRow("users").locator(".vadd").click(); await cellRow("users").locator("input.vtext").nth(0).fill("ann");
  await cellRow("users").locator(".vadd").click(); await cellRow("users").locator("input.vtext").nth(1).fill("bo");
  await page.waitForTimeout(1500);
  await cellRow("comments").locator(".vadd").click();
  const authors = () => cellRow("comments").locator(".vfield[data-f=author] select option").allInnerTexts();
  check(await until(async () => (await authors()).join() === '"ann","bo"'), `${label}: a comment's author is a pick of the users given now (${await authors()})`);
  await cellRow("comments").locator(".vfield[data-f=author] select").selectOption({ label: '"bo"' });
  await cellRow("comments").locator(".vfield[data-f=words] input").fill("hi");
  check(await until(async () => /^1$/.test(await out())), `${label}: the comment is taken (${await out()})`);
  await cellRow("users").locator(".vrow").nth(1).locator('button[aria-label^="remove"]').click();
  check(await until(async () => await cellRow("comments").locator('.vrow[data-k="0"] .vfield[data-f="author"].vbad').count() === 1), `${label}: a comment whose author is no user any more is refused at comments[0].author`);
  await page.click("#rnopen");
  check(await until(async () => await tabRow("comments").locator('.vrow[data-k="0"] .vfield[data-f="author"].vbad .vwhy').count() === 1), `${label}: on every view of it`);
  if (shots) await page.screenshot({ path: `${shots}/runner-comments-${label}-${scheme}.png` });
  await program("author: Int;\ncomments: [{ user: author, text: Str }; _];\ncount: comments.len;\ncount");
  check(await until(async () => await cellRow("author").count() === 1 && await cellRow("comments").count() === 1), `${label}: "every comment by the same user": author and comments`);
  await cellRow("author").locator("input.vnum").fill("7"); await cellRow("author").locator("input.vnum").press("Enter");
  await page.waitForTimeout(1000);
  await cellRow("comments").locator(".vadd").click();
  check(await until(async () => /7/.test(await cellRow("comments").locator(".vdecided").first().innerText()) && await cellRow("comments").locator(".vfield[data-f=user] input").count() === 0), `${label}: each comment's user is shown, decided by author, not edited`);

  // ---- Steps: the sensor
  await toNotebook();
  await page.selectOption("#examples", "sensor");
  check(await until(async () => /Supplied by Steps/.test(await page.textContent("#rnstrip")), 240000), `${label}: the sensor is supplied by Steps (${await page.textContent("#rnstrip")})`);
  await page.click("#rnopen"); await page.waitForTimeout(500);
  await tabRow("samples").locator(".vadd").click();
  await tabRow("samples").locator("input.vnum").first().fill("1200"); await tabRow("samples").locator("input.vnum").first().press("Enter");
  check(await until(async () => !(await page.locator("#rpstep").isDisabled()), 240000), `${label}: Step can be taken once the runner is built`);
  await page.click("#rpstep");
  check(await until(async () => /step 1\b/.test(await page.textContent("#rpstepn"))), `${label}: Step takes a step`);
  check(await tabRow("avg").locator("input").first().isDisabled() && /now/.test(await tabRow("avg").locator(".inmeta").innerText()), `${label}: a kept field is read-only after the first step, showing what it is now`);
  await page.click("#rpstep10");
  check(await until(async () => /step 11\b/.test(await page.textContent("#rpstepn"))), `${label}: Step ×10 takes ten`);
  check(await page.locator(".rp-table tbody tr").count() === 11, `${label}: the last steps are in a table`);
  if (shots) await page.screenshot({ path: `${shots}/runner-steps-${label}-${scheme}.png` });
  // `alarm: Bool;` ends the cell that declares the inputs: its control is there, and the cell
  // asks no question of it
  check(await cellRow("alarm").count() === 1, `${label}: the sensor's alarm has its control at the cell that declares it`);
  check(await page.evaluate(() => { const c = [...document.querySelectorAll("#cells .cell")].find(c => /alarm:\s+Bool;/.test(c.querySelector("textarea")?.value || "")); return !!c && !/→/.test(c.querySelector(".out")?.innerText || ""); }), `${label}: and that cell shows no question of it`);
  await page.click("#rpsreset");
  check(await until(async () => /no step yet/.test(await page.textContent("#rpstepn")) && !(await tabRow("avg").locator("input").first().isDisabled())), `${label}: Reset starts again, the kept fields editable`);

  // ---- Messages: the counter
  await toNotebook();
  await page.click("#reset"); await page.waitForTimeout(800);
  await program(COUNTER);
  check(await until(async () => /Supplied by Messages/.test(await page.textContent("#rnstrip")), 240000), `${label}: the counter is supplied by Messages`);
  await page.click("#rnopen");
  check(await until(async () => !(await page.locator("#rpsend").isDisabled()), 240000), `${label}: Send can be used once the runner is built`);
  for (let k = 0; k < 3; k++) { await page.locator(".rp-composer select").selectOption({ label: "Inc" }); await page.click("#rpsend"); await until(async () => await page.locator("#rplog li button").count() === k + 1); }
  // `Count` is a set (it narrows `now`), no input; `was` has the editor of its set, `Count`
  check(await cellRow("Count").count() === 0 && await tabRow("Count").count() === 0, `${label}: the set Count is no input`);
  check(await until(async () => /Count/.test(await tabRow("was").locator(".rp-set").textContent()) && await tabRow("was").locator("input.vnum").first().getAttribute("max") === "999"), `${label}: was has the editor of its set, Count (${await tabRow("was").locator(".rp-set").textContent().catch(() => "")})`);
  const model = async () => (await page.textContent("#rpmodel")).trim();
  check(await until(async () => await model() === "3"), `${label}: three messages: the model is 3 (${await model()})`);
  await page.click("#rpundo");
  check(await until(async () => await model() === "2" && await page.locator("#rplog li button").count() === 2), `${label}: undo last (${await model()})`);
  await page.locator('#rplog button[data-replay="0"]').click();
  check(await until(async () => await model() === "1" && await page.locator("#rplog li button").count() === 1), `${label}: replay to here (${await model()})`);

  // ---- Edit: Custom, put aside, brought back, and the generated cell again
  await page.click("#rprustsum");
  await page.click("#rnedit");
  check(await until(async () => /Custom/.test(await page.textContent("#rprustsum")) && !(await page.locator("#rnta").evaluate(t => t.readOnly))), `${label}: Edit makes the runner one's own (Custom)`);
  await page.locator("#rnta").evaluate(t => { t.focus(); t.setSelectionRange(t.value.length, t.value.length); });
  await page.keyboard.type("\n// mine\n");
  await page.waitForTimeout(1500);
  await page.selectOption("#rpkind", "Messages");
  check(await until(async () => /generated: Messages/.test(await page.textContent("#rprustsum")) && await page.locator('#rpkind option[value="custom"]').textContent() === "Custom (restore)"), `${label}: picking a kind puts it aside, "Custom (restore)"`);
  await page.selectOption("#rpkind", "custom");
  check(await until(async () => /Custom/.test(await page.textContent("#rprustsum")) && (await page.inputValue("#rnta")).includes("// mine")), `${label}: and it is brought back as it was`);
  await page.click("#rndefault");
  check(await until(async () => /generated: Messages/.test(await page.textContent("#rprustsum"))), `${label}: "Back to the generated cell"`);
  if (shots) await page.screenshot({ path: `${shots}/runner-messages-${label}-${scheme}.png` });

  if (phone) check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), `${label}: nothing is wider than the phone`);
  check(errors.length === 0, `${label}: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}
// a desktop of medium width: the Runner tab, opened, is given room for its two columns, and
// draws the lines from each output to the inputs it reads
{
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 900 } });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
  await page.evaluate(() => { for (const k of Object.keys(localStorage)) if (k.startsWith("graph.dockview")) localStorage.removeItem(k); });
  await page.reload(); await page.waitForSelector(".cell textarea");
  await page.click("#reset"); await page.waitForTimeout(800);
  await page.locator(".cell textarea").first().fill(THERMO);
  await page.waitForTimeout(1500);
  await page.click("#rnopen");
  let lines = 0;
  for (let t = 0; t < 200 && !lines; t++) { await page.waitForTimeout(150); lines = await page.locator("#rplines path").count(); }
  const w = await page.evaluate(() => document.getElementById("rpflow").getBoundingClientRect().width);
  check(lines > 0, `medium desktop: the Runner tab draws its lines (${lines} lines, ${Math.round(w)} px wide)`);
  check(await page.evaluate(() => document.getElementById("rpouts").getBoundingClientRect().left > document.getElementById("rpins").getBoundingClientRect().right), "medium desktop: in two columns");
  if (shots) await page.screenshot({ path: `${shots}/runner-medium.png` });
  check(errors.length === 0, `medium desktop: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}
// the other two themes, for the screenshots
if (shots) for (const [label, viewport, scheme] of [["desktop", { width: 1900, height: 1100 }, "dark"], ["phone", { width: 390, height: 844 }, "light"]]) {
  const ctx = await browser.newContext({ viewport, colorScheme: scheme });
  const page = await ctx.newPage();
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
  await page.click("#reset"); await page.waitForTimeout(800);
  await page.selectOption("#examples", "sensor");
  await page.waitForFunction(() => /Supplied by Steps/.test(document.querySelector("#rnstrip")?.textContent || ""), null, { timeout: 240000 }).catch(() => {});
  await page.click("#rnopen"); await page.waitForTimeout(3000);
  await page.screenshot({ path: `${shots}/runner-steps-${label}-${scheme}.png` });
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
