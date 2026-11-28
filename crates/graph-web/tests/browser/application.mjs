// The Application tab, the inputs' controls at their cells and the strip, in a browser
// (headless Chromium, playwright-core). The server builds and runs Rust for this (in
// bubblewrap): it needs `bwrap`, a Rust toolchain and the registry's crates on the machine.
// Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/application.mjs http://127.0.0.1:8799
//
// It checks that
// - the Application tab is open at first, beside the notebook; closed, the Panels menu and the strip's
//   "Application ↗" open it;
// - a program that exports nothing says so, with how to export one;
// - an export is a section named as in the program, with exactly its listed inputs (each
//   with the editor its cell has, one store: editing one sets the other) and its outputs
//   (each shown with a cell's views, numbers rounded with the whole value in the tooltip);
//   no internal labels, no "cell ↗" buttons: a name goes to its cell; an output hovered
//   (tapped) lights the inputs it reads;
// - a value outside an input's set cannot be given: a range of few values is a pick, a
//   bound is kept (`> 0`: -5 becomes 1), a condition no widget shows (`% 2 == 0`) is checked
//   live and not used (the last good value stays), a text not matching its pattern is not used;
// - `comments: [{ author: in users, words: Str }; _]`: the author is a pick of the users given
//   now; a comment whose author is no user any more is refused at `comments[0].author`, on
//   every view; and "every comment by the same user" (`user: author`) shows the user, not
//   editable;
// - `selected: in [id for id: _ in users]` with `users` a map: a pick of the ids there are
//   now, in the cell and the tab; a user added is one more choice, and the output follows the
//   pick; the user picked taken away, the pick is marked refused and keeps its value;
// - an export's inputs are those it lists and those its fields read (`Out: { total: n + m }`
//   takes n and m);
// - the sensor is a program on events: its Events pane sits directly in the tab (no `App`
//   section), a kind picked from the kinds it takes, its fields given (a window to the
//   channel "adc"), Enter and Send send it; the log, always open, has a row a settle, newest
//   on top, the event sent on the left and what the app emitted on the right; Undo, replay to
//   here, Reset;
// - the Application tab shows no Rust: its top bar links to Rust: Impls, whose last section
//   is the runner ("the runner: how the app is run"), read-only; Edit makes it Custom; a
//   change of the program says the generated Rust changed, with the change, and "Take the
//   generated one"; picking a kind puts a Custom runner aside (and it can be restored);
//   "Back to the generated Rust";
// - TodoMVC's page, an output of its export, can be clicked in the tab; its Events pane lists
//   the kinds of event the program writes, sends one with its fields (Enter), shows the page's
//   commands on demand, and lists the page's own clicks too, newest first;
// - the runner's section holds no input control and no output value: what a run gives (a
//   refusal, its state, what it printed) is under the outputs, a parameter of the runner
//   that is no input of the program (the room's `h`) a row of "The runner also takes";
//   where the Rust's answer differs from the notebook's it is said at the output;
// - at a phone's width nothing is wider than the phone; nothing throws.
// `SHOTS=dir` saves screenshots of the thermostat, the sensor and TodoMVC (desktop and
// phone, light and dark).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const shots = process.env.SHOTS;
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

const THERMO = 'Heat: id; Cool: id; Off: id;\nMode: Heat | Cool | Off;\ncelsius: F64;\nmode: Mode;\nlevel: in 1..=5;\nexport Thermostat: { celsius, mode, level,\n    fahrenheit: celsius * 1.8 + 32.0,\n    on: match mode { Heat => celsius < 20.0, Cool => celsius > 25.0, Off => false },\n    boost: level * 10 };\n';

async function open(viewport, scheme, phone) {
  const ctx = await browser.newContext({ viewport, colorScheme: scheme, hasTouch: phone });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell .cm-content");
  // (the layout kept from a visit before is not this test's)
  await page.evaluate(() => { for (const k of Object.keys(localStorage)) if (k.startsWith("graph.dockview")) localStorage.removeItem(k); });
  await page.reload(); await page.waitForSelector(".cell .cm-content");
  await page.click("#reset"); await page.waitForTimeout(800);
  const until = async (f, ms = 30000) => { const t = Date.now(); while (Date.now() - t < ms) { if (await f().catch(() => false)) return true; await page.waitForTimeout(150); } return false; };
  return { ctx, page, errors, until };
}

for (const [label, viewport, scheme] of [["desktop", { width: 1900, height: 1100 }, "light"], ["phone", { width: 390, height: 844 }, "dark"]]) {
  const phone = label === "phone";
  const { ctx, page, errors, until } = await open(viewport, scheme, phone);
  const cellRow = p => page.locator(`#cells .row.inp[data-p="${p}"]`);
  const tabRow = p => page.locator(`#apexports .row.inp[data-p="${p}"]`);
  const outRow = (x, o) => page.locator(`#apexports .ap-out[data-x="${x}"][data-o="${o}"]`);
  // (what an output shows: the view picked, without its tab bar)
  const outV = async (x, o) => ((await outRow(x, o).locator(".ap-val .viewsrc").innerText().catch(() => "")) || "").replace(/^→\s*/, "").trim();
  const tabOpen = () => page.evaluate(() => [...document.querySelectorAll("#work .dv-tab")].some(t => /Application/.test(t.textContent)));
  const toNotebook = async () => { if (phone) { await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click(); await page.waitForTimeout(300); } };
  const toApp = async () => { await toNotebook(); await page.click("#rnopen"); await page.waitForTimeout(400); };
  // Rust: Impls, at the runner, from the Application tab's link
  const toImpls = async () => { await toApp(); await page.click("#aprustlink"); await page.waitForTimeout(400); };
  const implsActive = () => page.evaluate(() => [...document.querySelectorAll("#work .dv-tab")].some(t => /Rust: Impls/.test(t.textContent) && t.closest(".dv-active-tab")));
  const program = async text => { await toNotebook(); await page.locator(".cell .cm-content").first().fill(text); };
  const out = async () => ((await page.locator(".cell .out").first().innerText()) || "").trim();
  const tap = async l => { if (phone) await l.tap(); else await l.click(); };
  // the runner's section (in Rust: Impls): no control of an input, no value of an output
  // (those are the export's); and the Application tab: no Rust code
  const rustHoldsNoValues = () => page.evaluate(() => !document.getElementById("rprust").querySelector(".row.inp, .inslot, .inbox, input.v, select.v, .ap-out, .ap-val, .rn-out, .rn-value, .rn-state")
    && !!document.querySelector('.rustpane[data-id="rustimpls"] #rprust') && !document.getElementById("apbody").querySelector("#rned, #rnta, .cm-editor, #rnedit, #rndefault, #rpdiff"));

  // ---- open at first; closed, opened again from the Panels menu and from the strip
  check(await tabOpen(), `${label}: the Application tab is open at first`);
  const closeApp = async () => { await page.evaluate(() => [...document.querySelectorAll("#work .dv-tab")].find(t => /Application/.test(t.textContent))?.querySelector(".dv-default-tab-action")?.click()); await page.waitForTimeout(400); };
  await closeApp();
  check(!(await tabOpen()), `${label}: it closes`);
  check(await page.locator('#panels option[value="application"]').textContent() === "Application", `${label}: the Panels menu names it Application`);
  await page.selectOption("#panels", "application"); await page.waitForTimeout(500);
  check(await tabOpen() && await page.locator("#apbody").isVisible(), `${label}: the Panels menu opens it`);
  await closeApp();
  await toNotebook();
  check(/Application ↗/.test(await page.textContent("#rnopen")), `${label}: the strip's button is "Application ↗"`);
  await page.click("#rnopen"); await page.waitForTimeout(500);
  check(await tabOpen(), `${label}: the strip's "Application ↗" opens it`);

  // ---- a program that exports nothing
  await program("n: Int32;\ntwice: n * 2;\ntwice");
  await toApp();
  check(await until(async () => /exports nothing/.test(await page.textContent("#apnone")) && /export App: \{ n, total: … \};/.test(await page.textContent("#apnone"))), `${label}: a program that exports nothing says how to export one (${(await page.textContent("#apnone")).slice(0, 80)})`);
  check(await until(async () => /exports nothing · 1 input/.test(await page.textContent("#rnstrip"))), `${label}: and the strip says so (${await page.textContent("#rnstrip")})`);

  // ---- an export: its inputs and outputs
  await program(THERMO);
  check(await until(async () => /^Thermostat · 3 inputs$/.test((await page.textContent("#rnstrip")).trim())), `${label}: the strip names the export (${await page.textContent("#rnstrip")})`);
  check(await until(async () => await cellRow("celsius").count() === 1 && await cellRow("level").count() === 1), `${label}: each input has its control at the cell that declares it`);
  check(JSON.stringify(await cellRow("level").locator("select option").allInnerTexts()) === JSON.stringify(["1", "2", "3", "4", "5"]), `${label}: a range of few values is a pick of them, and nothing else`);
  check(await cellRow("mode").locator("select option").allInnerTexts().then(o => o.join()) === "Heat,Cool,Off", `${label}: a choice of tags is a pick`);
  await cellRow("celsius").locator("input.vnum").fill("10"); await cellRow("celsius").locator("input.vnum").press("Enter");
  await toApp();
  check(await until(async () => await page.locator("#apexports .ap-x").count() === 1 && (await page.locator("#apexports .ap-x h3").innerText()).trim() === "Thermostat"), `${label}: one section, named as in the program`);
  check(await until(async () => JSON.stringify(await page.locator("#apexports .ap-in").evaluateAll(rs => rs.map(r => r.dataset.p))) === '["celsius","mode","level"]'), `${label}: exactly its listed inputs, in order (${await page.locator("#apexports .ap-in").evaluateAll(rs => rs.map(r => r.dataset.p))})`);
  check(await until(async () => await tabRow("celsius").locator("input.vnum").inputValue() === "10"), `${label}: the tab's editor follows the cell's control`);
  check(await until(async () => /^50(f64)?\b/.test(await outV("Thermostat", "fahrenheit")), 240000), `${label}: an output shows its value (${await outV("Thermostat", "fahrenheit")})`);
  check(await page.locator("#apexports .ap-out").evaluateAll(rs => rs.map(r => r.dataset.o).join()) === "fahrenheit,on,boost", `${label}: its outputs are the fields it works out`);
  const text = await page.textContent("#apexports");
  check(!/what it takes|STRUCTS RUST RUNS|takes its own fields|cell ↗|Inputs from the notebook/i.test(text), `${label}: no internal labels or "cell ↗" buttons`);
  await tabRow("level").locator("select").selectOption({ label: "3" });
  check(await until(async () => /^30\b/.test(await outV("Thermostat", "boost"))), `${label}: an input changed in the tab works it out again (${await outV("Thermostat", "boost")})`);
  await toNotebook();
  check(await until(async () => await cellRow("level").locator("select").evaluate(s => s.options[s.selectedIndex].text) === "3"), `${label}: and the cell's control follows the tab`);
  await toApp();
  // a number with many digits is rounded, the whole of it in the tooltip
  await tabRow("celsius").locator("input.vnum").fill("21.123456789"); await tabRow("celsius").locator("input.vnum").press("Enter");
  check(await until(async () => /^70\.0?2(f64)?\b/.test(await outV("Thermostat", "fahrenheit")) && /70\.02222/.test(await outRow("Thermostat", "fahrenheit").locator(".ap-val").getAttribute("title") || "")), `${label}: a number is rounded, the whole value on hover (${await outV("Thermostat", "fahrenheit")})`);
  // an output picked lights the inputs it reads
  if (phone) await outRow("Thermostat", "on").locator(".ap-val").tap(); else await outRow("Thermostat", "on").hover();
  const lit = await page.locator("#apexports .ap-in.ap-lit").evaluateAll(rs => rs.map(r => r.dataset.p).sort().join());
  check(lit === "celsius,mode", `${label}: an output picked lights the inputs it reads (${lit})`);
  // a name goes to its cell
  await tap(tabRow("level").locator(".ap-n"));
  check(await until(async () => await cellRow("level").isVisible() && (phone || await page.evaluate(() => document.activeElement?.closest?.("#cells .row.inp")?.dataset.p) === "level")), `${label}: an input's name goes to its control at its cell`);
  await toApp();
  check(await page.locator("#apexports .ap-rustgave").count() === 0, `${label}: the Rust's run and the notebook agree: no difference shown`);
  check(await until(async () => /run by the generated Rust ↗/.test(await page.textContent("#aprustlink"))) && await page.locator("#aprustlink").isVisible(), `${label}: the Application tab says what runs it, a link (${await page.textContent("#aprustlink")})`);
  await page.click("#aprustlink"); await page.waitForTimeout(400);
  check(await implsActive() && await page.locator("#rprust").isVisible() && /^The runner: how the app is run \(generated\)/.test(await page.textContent("#rprustsum")), `${label}: the link opens Rust: Impls at the runner's section (${await page.textContent("#rprustsum")})`);
  check(await page.locator("#rnta .cm-content").evaluate(t => t.readOnly) && /fn main|Thermostat/.test(await page.locator("#rnta .cm-content").evaluate(t => t.value)), `${label}: the runner's Rust is there, read-only`);
  check(await rustHoldsNoValues(), `${label}: the runner's section holds no input control and no output value, the Application tab no Rust`);
  // Edit: one's own; the program changed: the generated base changed, said with the change;
  // "Take the generated one"
  await page.click("#rnedit");
  check(await until(async () => /Custom/.test(await page.textContent("#rprustsum")) && !(await page.locator("#rnta .cm-content").evaluate(t => t.readOnly))), `${label}: Edit makes the runner one's own (Custom)`);
  // (an input more: the runner's `run` takes one parameter more)
  await program(THERMO.replace("level: in 1..=5;", "level: in 1..=5;\nfan: Bool;").replace("mode, level,", "mode, level, fan,"));
  await toImpls();
  check(await until(async () => await page.locator("#rpdiff").isVisible() && /changed since you edited it/.test(await page.textContent("#rpdiff")), 240000), `${label}: the generated Rust changed: said, at the runner (${(await page.locator("#rpdiff > div").innerText()).slice(0, 80)})`);
  await page.click("#rpdiffshow");
  check(/^\+.*fan/m.test(await page.locator("#rpdiff pre").innerText()), `${label}: with the change, on demand`);
  await page.click("#rptake");
  check(await until(async () => /\(generated\)/.test(await page.textContent("#rprustsum")) && await page.locator("#rpdiff").isHidden() && await page.locator("#rnta .cm-content").evaluate(t => t.readOnly)), `${label}: "Take the generated one"`);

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
  await until(async () => await cellRow("even").locator(".inbox.checking").count() === 0);
  await cellRow("even").locator("input.vnum").fill("3"); await cellRow("even").locator("input.vnum").press("Enter");
  check(await until(async () => /not used: .*in use: 4/.test(await cellRow("even").locator(".inmeta").innerText())), `${label}: a condition no widget shows is checked live: not used, the last good value stays (${await cellRow("even").locator(".inmeta").innerText()})`);
  check(/14$/.test(await out()), `${label}: and the program still has the good one (${await out()})`);

  // ---- a choice said with another input
  await program("users: [Str; _];\ncomments: [{ author: in users, words: Str }; _];\nexport Feed: { users, comments, count: comments.len };\nFeed.count");
  check(await until(async () => await cellRow("users").count() === 1 && await cellRow("comments").count() === 1), `${label}: users and comments have their controls`);
  await cellRow("users").locator(".vrow.vnew input.vtext").fill("ann");
  await cellRow("users").locator(".vrow.vnew input.vtext").fill("bo");
  await page.waitForTimeout(1500);
  const authors = () => cellRow("comments").locator(".vrow.vnew .vfield[data-f=author] select option").allInnerTexts();
  check(await until(async () => (await authors()).join() === '"ann","bo"'), `${label}: a comment's author is a pick of the users given now (${await authors()})`);
  // (a pick in the empty row makes the member, as typing does)
  await cellRow("comments").locator(".vrow.vnew .vfield[data-f=author] select").selectOption({ label: '"bo"' });
  await cellRow("comments").locator('.vrow[data-k="0"] .vfield[data-f=words] input').fill("hi");
  check(await until(async () => /^1$/.test(await out())), `${label}: the comment is taken (${await out()})`);
  await cellRow("users").locator(".vrow").nth(1).locator('button[aria-label^="remove"]').click();
  check(await until(async () => await cellRow("comments").locator('.vrow[data-k="0"] .vfield[data-f="author"].vbad').count() === 1), `${label}: a comment whose author is no user any more is refused at comments[0].author`);
  await toApp();
  check(await until(async () => await tabRow("comments").locator('.vrow[data-k="0"] .vfield[data-f="author"].vbad .vwhy').count() === 1), `${label}: on every view of it`);
  // ---- one of the ids a map has now (the reactive page's `selected`; named `people`, since
  // the `users` given above, a list, is kept for that name)
  await program('people: { who: name for [who, name] in [[Str, Str]; _] }: {};\nselected: in [who for who: _ in people];\nexport Look: { people, selected, shown: (get: { from: people, at: selected }).value };\nLook.shown');
  check(await until(async () => await cellRow("people").count() === 1 && await cellRow("selected").count() === 1), `${label}: people and selected have their controls`);
  const addUser = async (id, name) => {
    const row = cellRow("people").locator(".vrow.vnew");
    await row.locator("input").first().fill(id);
    const k = await cellRow("people").locator(".vrow[data-k]").count();
    await cellRow("people").locator(`.vrow[data-k="${k - 1}"] input`).nth(1).fill(name);
  };
  await addUser("u1", "Ann"); await addUser("u2", "Bo");
  const ids = () => cellRow("selected").locator("select option").allInnerTexts();
  check(await until(async () => (await ids()).join() === '"u1","u2"'), `${label}: selected is a pick of the users' ids (${await ids()})`);
  await addUser("u3", "Cy");
  check(await until(async () => (await ids()).join() === '"u1","u2","u3"'), `${label}: a user added is one more choice (${await ids()})`);
  await cellRow("selected").locator("select").selectOption({ label: '"u3"' });
  check(await until(async () => /Cy/.test(await out())), `${label}: the page follows the pick (${await out()})`);
  await toApp();
  check(await until(async () => (await tabRow("selected").locator("select option").allInnerTexts()).join() === '"u1","u2","u3"'), `${label}: the Application tab's pick is the same`);
  await toNotebook();
  await cellRow("people").locator('.vrow[data-k="2"]').locator('button[aria-label^="remove"]').click();
  check(await until(async () => await cellRow("selected").locator("select.refused, .refused select, .doorrefused select").count() >= 1 || /refused|not in/.test(await cellRow("selected").innerText())), `${label}: an id no longer among them is marked refused (${await cellRow("selected").innerText()})`);
  check(await until(async () => /u3/.test(await cellRow("selected").locator("select").evaluate(s => s.options[s.selectedIndex]?.text || ""))), `${label}: and is not changed to another (${await cellRow("selected").locator("select").evaluate(s => s.options[s.selectedIndex]?.text || "")})`);
  await program("author: Int;\ncomments: [{ user: author, text: Str }; _];\ncount: comments.len;\ncount");
  check(await until(async () => await cellRow("author").count() === 1 && await cellRow("comments").count() === 1), `${label}: "every comment by the same user": author and comments`);
  await cellRow("author").locator("input.vnum").fill("7"); await cellRow("author").locator("input.vnum").press("Enter");
  await page.waitForTimeout(1000);
  check(await until(async () => /7/.test(await cellRow("comments").locator(".vdecided").first().innerText()) && await cellRow("comments").locator(".vfield[data-f=user] input").count() === 0), `${label}: each comment's user is shown, decided by author, not edited`);

  // ---- an export's inputs: those it lists, and the inputs of the program its fields read
  await program("n: Int32;\nm: Int32;\nexport Out: { n, total: n + m };\n");
  await toApp();
  check(await until(async () => JSON.stringify(await page.locator("#apexports .ap-in").evaluateAll(rs => rs.map(r => r.dataset.p))) === '["n","m"]', 240000), `${label}: an export's inputs are those its fields read too (${await page.locator("#apexports .ap-in").evaluateAll(rs => rs.map(r => r.dataset.p))})`);

  // ---- Events: the sensor, in the Events pane (no App section: one level less)
  await toNotebook();
  await page.selectOption("#examples", "sensor");
  check(await until(async () => /on events · 0 sent/.test(await page.textContent("#rnstrip")), 240000), `${label}: the sensor is run on events, and the strip leads with that (${await page.textContent("#rnstrip")})`);
  await toApp();
  check(await page.locator("#apexports .ap-x", { hasText: /^\s*App\b/ }).count() === 0 && await page.locator("#apevents").isVisible(), `${label}: the Events pane sits directly in the tab, no App section`);
  check(await page.locator("#apnone").isHidden(), `${label}: a program on events does not lead with "exports nothing"`);
  check(await until(async () => !(await page.locator("#evsend").isDisabled()), 240000), `${label}: Send can be used once the Rust is built`);
  check((await page.locator("#evsend").innerText()).trim() === "Send" && !/\bhand(ed|s)? in\b|\bhand it\b/i.test(await page.locator("#apevents").innerText()), `${label}: the button is Send, and nothing says "hand in"`);
  const kinds = await page.locator("#evkinds .ev-kind").allInnerTexts();
  check(kinds.join() === "Samples,Measured,Log,HighChanged", `${label}: the picker lists the kinds of event the app takes (${kinds})`);
  await page.locator("#evkinds .ev-kind", { hasText: "Samples" }).click();
  check(await page.locator("#evkinds .ev-kind.on").innerText() === "Samples" && await page.locator("#evfields .vfield").count() >= 2, `${label}: picking a kind shows a form of its fields`);
  const fields = page.locator("#evfields");
  await fields.locator('.vfield[data-f="to"] select').first().selectOption({ label: "Topic" });
  const topic = fields.locator('.vfield[data-f="to"] input.vtext').first();
  await topic.fill("adc");
  const add = fields.locator(".vrow.vnew input.vnum").first();
  await add.fill("4095"); await add.press("Tab");
  await page.waitForTimeout(300);
  // Enter sends
  await topic.press("Enter");
  check(await until(async () => await page.locator("#evlog .ev-row").count() === 1, 60000), `${label}: Enter sends`);
  for (let k = 1; k < 7; k++) { await page.click("#evsend"); await until(async () => await page.locator("#evlog .ev-row").count() === k + 1, 60000); }
  check(await until(async () => /^7 sent/.test(await page.locator("#evsub").innerText())), `${label}: each event sent, counted (${await page.locator("#evsub").innerText()})`);
  const order = await page.locator("#evlog .ev-row").evaluateAll(rs => rs.map(r => r.dataset.k).join());
  check(order === "6,5,4,3,2,1,0", `${label}: the newest settle is on top (${order})`);
  const top = page.locator("#evlog .ev-row").first();
  const sentCol = await top.locator(".ev-sent").innerText(), outCol = await top.locator(".ev-out").innerText();
  check(/Samples/.test(sentCol) && /adc/.test(sentCol) && await top.locator(".ev-sent .ev-k").innerText() === "Samples", `${label}: the left column is the event sent, its kind in bold (${sentCol})`);
  const anyOut = (await page.locator("#evlog .ev-out").allInnerTexts()).join("\n");
  check(/Measured/.test(anyOut) && /Log/.test(anyOut), `${label}: the right column is what the app emitted, the crossing's Log line among them (${anyOut.slice(0, 300)})`);
  check(await page.locator("#apevents details").count() === 0 && await page.locator("#evlog").isVisible(), `${label}: the log is always open (nothing to fold)`);
  check(/Sent/i.test(await page.locator(".ev-head").innerText().catch(() => "")) || phone, `${label}: the log's columns are headed Sent and Emitted`);
  await page.click("#evundo");
  check(await until(async () => await page.locator("#evlog .ev-row").count() === 6 && await page.locator("#evlog .ev-row").first().getAttribute("data-k") === "5"), `${label}: Undo takes the newest back`);
  await page.locator('#evlog .ev-row[data-k="0"] .ev-replay').click();
  check(await until(async () => await page.locator("#evlog .ev-row").count() === 1), `${label}: replay to here`);
  await page.click("#evreset");
  check(await until(async () => await page.locator("#evlog .ev-row").count() === 0 && await page.locator("#evempty").isVisible()), `${label}: Reset`);

  // ---- Edit: Custom, put aside, brought back, and the generated Rust again (the runner in
  // Rust: Impls; the kind is picked in the Application tab)
  await toImpls();
  check(await implsActive() && /generated: Events/.test(await page.textContent("#rprustsum")), `${label}: the sensor's runner, in Rust: Impls (${await page.textContent("#rprustsum")})`);
  await page.click("#rnedit");
  check(await until(async () => /Custom/.test(await page.textContent("#rprustsum")) && !(await page.locator("#rnta .cm-content").evaluate(t => t.readOnly))), `${label}: Edit makes the Rust one's own (Custom)`);
  await page.locator("#rnta .cm-content").evaluate(t => { t.focus(); t.setSelectionRange(t.value.length, t.value.length); });
  await page.keyboard.type("\n// mine\n");
  await page.waitForTimeout(1500);
  await toApp();
  check(/run by your own Rust/.test(await page.textContent("#aprustlink")), `${label}: the Application tab says the app is run by one's own Rust`);
  await page.selectOption("#rpkind", "Events");
  check(await until(async () => /generated: Events/.test(await page.textContent("#rprustsum")) && /restore/.test(await page.locator('#rpkind option[value="custom"]').textContent())), `${label}: picking a kind puts it aside, to restore`);
  await page.selectOption("#rpkind", "custom");
  check(await until(async () => /Custom/.test(await page.textContent("#rprustsum")) && (await page.locator("#rnta .cm-content").evaluate(t => t.value)).includes("// mine")), `${label}: and it is brought back as it was`);
  await toImpls();
  await page.click("#rndefault");
  check(await until(async () => /generated: Events/.test(await page.textContent("#rprustsum"))), `${label}: "Back to the generated Rust"`);
  check(await page.locator("#rprust").isVisible() && await rustHoldsNoValues(), `${label}: the runner's section, shown, holds no input control and no output value`);

  // ---- a parameter of the runner that is no input of the program: a row of its own,
  // labelled the runner's, never in the runner's Rust section
  await toNotebook();
  await page.selectOption("#examples", "room");
  await toApp();
  check(await until(async () => await page.locator('#aprunner .row.inp[data-p="h"]').isVisible(), 240000), `${label}: the room's runner takes wide's h: a row of "The runner also takes", shown`);
  check(/wide/.test(await page.locator('#aprunner .row.inp[data-p="h"] .ap-of').innerText()), `${label}: labelled as the field of wide the runner runs`);
  check(await rustHoldsNoValues(), `${label}: and not in the runner's Rust section`);

  if (phone) check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), `${label}: nothing is wider than the phone`);
  check(errors.length === 0, `${label}: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}

// ---- TodoMVC: a page on events; the tab's Events pane sends an event and shows it
{
  const { ctx, page, errors, until } = await open({ width: 1600, height: 1000 }, "light", false);
  await page.selectOption("#examples", "todomvc");
  await page.click("#rnopen");
  const cellFrame = () => page.locator("#cells .cell:has(iframe.page)").last().frameLocator("iframe.page");
  check(await until(async () => await cellFrame().locator("#todoapp").count() === 1 && await page.locator("#apevents").isVisible() && await page.locator("#evkinds .ev-kind").count() > 0, 240000), "todomvc: the tab shows the Events pane, with the kinds of event the program writes");
  const kinds = await page.locator("#evkinds .ev-kind").allInnerTexts();
  check(kinds.includes("NewTodo"), `todomvc: NewTodo is one of them (${kinds})`);
  await page.locator("#evkinds .ev-kind", { hasText: /^NewTodo$/ }).click();
  const f = page.locator("#evfields");
  const to = f.locator('.vfield[data-f="to"] select').first();
  if (await to.count()) await to.selectOption({ label: "todomvc" });
  const value = f.locator('.vfield[data-f="value"] input').first();
  await value.fill("Milk"); await value.press("Enter");
  check(await until(async () => /Milk/.test(await cellFrame().locator("#todo-list").innerText().catch(() => "")), 60000), "todomvc: an event sent from the tab changes the page in its cell");
  const row = page.locator("#evlog .ev-row").first();
  check(await until(async () => /NewTodo/.test(await row.locator(".ev-sent").innerText()) && /Milk/.test(await row.locator(".ev-sent").innerText()) && /page: .*Insert/.test(await row.locator(".ev-out").innerText()), 5000), `todomvc: the row shows the event sent and the page's commands (${await row.innerText().catch(() => "")})`);
  await row.locator(".ev-page").click();
  check(/Insert/.test(await row.locator(".ev-more").innerText()), "todomvc: the page's commands in detail, on demand");
  // a todo typed in the page is a row too, on top
  const box = cellFrame().locator(".tm-new").first();
  await box.fill("Eggs"); await box.press("Enter");
  check(await until(async () => await page.locator("#evlog .ev-row").count() === 2 && /Eggs/.test(await page.locator("#evlog .ev-row").first().innerText()), 30000), `todomvc: a todo added in the page is the newest row (${await page.locator("#evlog .ev-row").first().innerText().catch(() => "")})`);
  await value.fill("Bread"); await page.click("#evsend");
  check(await until(async () => JSON.stringify(await page.locator("#evlog .ev-row .ev-sent").allInnerTexts().then(t => t.map(x => /Bread/.test(x) ? "B" : /Eggs/.test(x) ? "E" : /Milk/.test(x) ? "M" : "?"))) === '["B","E","M"]', 30000), "todomvc: several sends keep newest-first order");
  check(!/page\.view/.test(await page.locator("#evlog").innerText()), "todomvc: no event is shown by its place in the page");
  check(errors.length === 0, `todomvc: nothing throws ${JSON.stringify(errors)}`);
  await ctx.close();
}

// ---- the screenshots: the thermostat, the sensor and TodoMVC, desktop and phone, light and dark
if (shots) for (const [label, viewport] of [["desktop", { width: 1600, height: 1000 }], ["phone", { width: 390, height: 844 }]]) for (const scheme of ["light", "dark"]) {
  const phone = label === "phone";
  const { ctx, page, until } = await open(viewport, scheme, phone);
  for (const ex of ["thermostat", "sensor", "todomvc"]) {
    if (phone) { await page.locator("#work .dv-tab", { hasText: "Notebook" }).first().click(); await page.waitForTimeout(300); }
    await page.selectOption("#examples", ex);
    await page.click("#rnopen");
    await until(async () => await page.locator("#apexports .ap-x").count() > 0, 240000);
    if (ex === "thermostat") {
      await page.locator('#apexports .row.inp[data-p="celsius"] input.vnum').fill("18.5");
      await page.locator('#apexports .row.inp[data-p="celsius"] input.vnum').press("Enter");
      await until(async () => /65\.3/.test(await page.locator('#apexports .ap-out[data-o="fahrenheit"]').innerText()), 60000);
    }
    if (ex === "sensor") {
      await until(async () => !(await page.locator("#evsend").isDisabled()), 240000);
      for (let k = 0; k < 3; k++) { await page.click("#evsend"); await until(async () => await page.locator("#evlog .ev-row").count() === k + 1, 60000); }
    }
    if (ex === "todomvc") await until(async () => await page.locator("#apevents").isVisible(), 240000);
    await page.waitForTimeout(1500);
    await page.screenshot({ path: `${shots}/${ex}-${label}-${scheme}.png` });
  }
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
