// The hover card (headless Chromium, playwright-core): a value as a debugger's watch window
// shows it, and its flow (`/api/inspect`). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/hovercard.mjs http://127.0.0.1:8799 [shots-dir]
//
// It checks
// - Fields, the default view: every field flat, `name: value`, no rules and no "from the
//   library"; a field nobody narrowed is its set; where a field is written shows on hover;
// - a nested value is short, `{..}` or `[3 items]`, in every column, and opens in place by
//   its caret on the left; a value that holds itself (`states`) is not written again, and
//   opens on demand; no column grows with what is nested;
// - a set of texts a template writes reads as the texts it is (`f"<div>…{Str}…"`), never a
//   regex; a length is `Int64: >= 0`;
// - Flow: each step drawn as its own struct, as written, laid out (ELK) as the merged tree
//   the steps are, right to left: the value leftmost with every field, the most general
//   rightmost; a line from each step to each step it narrows, the only lines at rest; for
//   each field a line from each statement of it to the nearer one or to the value's row, port
//   to port, drawn only while the field (or a step that says it) is hovered, moving nothing;
//   no line crosses a struct; a step folded to one line and the
//   library's steps hidden, kept in the browser with the view;
// - a list of 100, an endless one stopping at 1 000 members and ↓ showing more;
// - a value that waits says for what;
// - Events 7's `hall` (an `EventHandler` and a `div`): every field, `states: [Self; _]`,
//   no `?`; its flow, two lines of steps meeting in `hall`; a door given what it heard: its states'
//   members `Self`, each opening on demand (the running program's card: `tests/all/inspect.rs`);
// - Enter makes a value the subject with a path at the top, Backspace goes back; C copies;
// - a click pins the card, Esc closes it; Alt+Enter pins it at the caret;
// - on a phone a tap only places the caret (a tap on a value after ⟶ opens nothing), the ⓘ
//   beside the name at the caret opens the card pinned as a sheet, both views fit without the
//   page scrolling sideways (tests/browser/touch.mjs has the rest of a touch screen); dark
//   mode is legible; nothing throws.
// With a second argument, screenshots of each case are written there (`after-*.png`).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const shots = process.argv[3] || null;
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

async function open(viewport, scheme) {
  const ctx = await browser.newContext({ viewport, colorScheme: scheme || "light", hasTouch: viewport.width < 600, isMobile: viewport.width < 600 });
  await ctx.grantPermissions(["clipboard-read", "clipboard-write"], { origin: base }).catch(() => {});
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/");
  await page.waitForSelector(".cell .cm-content");
  return { ctx, page, errors };
}
// types a notebook of one cell per text, and lets it run
async function notebook(page, texts) {
  await page.click("#reset").catch(() => {});
  await page.waitForTimeout(700);
  for (let k = 0; k < texts.length; k++) {
    if (k > 0) { await page.click("#addcell"); await page.waitForTimeout(250); }
    await page.locator(".cell .cm-content").nth(k).fill(texts[k]);
  }
  await page.waitForTimeout(2500);
}
// the place of the `nth` whole word `word` in the cells' text
async function wordAt(page, word, nth = 0) {
  return page.evaluate(([word, nth]) => {
    let seen = 0;
    for (const pre of document.querySelectorAll(".cell .ed .cm-content")) {
      const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n;
      while ((n = w.nextNode())) {
        if (n.parentElement.closest(".hint")) continue;
        const re = new RegExp(`(^|[^\\w])${word}(?![\\w])`, "g"); let m;
        while ((m = re.exec(n.data))) {
          if (seen++ < nth) continue;
          const i = m.index + m[1].length, rg = document.createRange(); rg.setStart(n, i); rg.setEnd(n, i + Math.min(2, word.length));
          const r0 = rg.getBoundingClientRect();
          if (r0.top < 60 || r0.bottom > innerHeight - 60) n.parentElement.scrollIntoView({ block: "center" });
          const q = rg.getBoundingClientRect(); return { x: q.left + q.width / 2, y: q.top + q.height / 2 };
        }
      }
    }
    return null;
  }, [word, nth]);
}
const card = page => page.locator("#hovercard");
async function hover(page, word, nth = 0) {
  await wordAt(page, word, nth); await page.waitForTimeout(300);
  const at = await wordAt(page, word, nth);
  if (!at) { check(false, `found the word ${word}`); return null; }
  await page.mouse.move(at.x, at.y); await page.mouse.move(at.x + 1, at.y);
  await page.waitForFunction(() => { const c = document.getElementById("hovercard"); return c && !c.hidden && c.querySelector(".hc-foot"); }, null, { timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(300);
  return at;
}
// pins the card under the pointer: a click inside it
async function pin(page) {
  await card(page).locator(".hc-head").click();
  await page.waitForTimeout(200);
}
// the rows, each as its text (`name: value`)
const rows = async page => (await card(page).locator(".hc-row").evaluateAll(rs => rs.map(r => r.innerText.replace(/\s+/g, " ").trim()))).filter(Boolean);
const body = async page => (await rows(page)).join("\n");
const text = async page => (await card(page).textContent().catch(() => "")) || "";
async function settle(page) {
  await page.waitForTimeout(250);
  await page.waitForFunction(() => window.__cardBusy !== true, null, { timeout: 10000 }).catch(() => {});
  await page.waitForTimeout(900);
}
async function shot(page, name) {
  if (!shots) return;
  const c = card(page);
  if (!(await c.isVisible())) return;
  const box = await c.boundingBox();
  const vp = page.viewportSize();
  const clip = { x: Math.max(0, box.x - 12), y: Math.max(0, box.y - 40), width: Math.min(vp.width - Math.max(0, box.x - 12), box.width + 24), height: Math.min(vp.height - Math.max(0, box.y - 40), box.height + 52) };
  await page.screenshot({ path: `${shots}/${name}.png`, clip });
}

const ROOM = "/// A room: its width and height, and the area they make.\nRoom: { w: Int32, h: Int32, area: w * h }";
const row = async (page, name) => (await rows(page)).find(r => r.startsWith(name + " ") || r.startsWith(name + ":") || r.startsWith("▸ " + name) || r.startsWith("▾ " + name) || r.startsWith("• " + name)) || "";
async function view(page, v) {
  await card(page).locator(`[data-view="${v}"]`).click(); await page.waitForTimeout(300);
  if (v === "flow") await laid(page);
}
// the Flow view laid out
async function laid(page) {
  await page.waitForFunction(() => document.querySelector("#hovercard .hc-graph.laid") && window.__cardBusy !== true, null, { timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(200);
}
// The Flow view as drawn: each struct (its step's name, or "" for the value) with its box;
// each line (merge `m`, from a step to a step it narrows or to the value; or field `f`, one
// for each field a bundle carries from a step to a nearer step or the value), whether it is
// lit; and each drawn piece (a merge line, a bundle's trunk, its lanes, a field's tap) that
// passes through a struct it does not start or end at.
async function graph(page) {
  return card(page).locator(".hc-graph").evaluate(g => {
    const rect = el => { const r = el.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom }; };
    const nodes = [...g.querySelectorAll(".hc-gn")].map(n => ({ id: n.dataset.n, name: n.dataset.step || "", box: rect(n.querySelector(".hc-gb")), folded: n.classList.contains("folded") }));
    const name = id => nodes.find(n => n.id === id)?.name ?? "?";
    const svg = g.querySelector(".hc-gsvg"), m = svg.getScreenCTM();
    const lines = [], crossing = [], drawn = [];
    for (const e of g.querySelectorAll(".hc-ge")) {
      // (a field's lines are drawn only while it is lit: each is measured shown)
      const shown = getComputedStyle(e).display !== "none";
      e.style.display = "inline";
      const p = e.querySelector("path"), len = p.getTotalLength();
      let crosses = "";
      for (let d = 0; d <= len && !crosses; d += 3) {
        const q = p.getPointAtLength(d).matrixTransform(m);
        for (const n of nodes) if (n.id !== e.dataset.a && n.id !== e.dataset.b && q.x > n.box.l + 1 && q.x < n.box.r - 1 && q.y > n.box.t + 1 && q.y < n.box.b - 1) crosses = n.name || "the value";
      }
      e.style.display = "";
      const from = name(e.dataset.a), to = name(e.dataset.b), hot = e.classList.contains("hot");
      if (shown && !e.classList.contains("hc-gm")) drawn.push({ from, to, f: e.dataset.f || e.dataset.fs || "", tap: e.classList.contains("hc-gtap") });
      if (crosses) crossing.push(`${from}>${to || "value"} ${e.dataset.fs || e.dataset.f || ""} through ${crosses}`);
      if (e.classList.contains("hc-gm")) lines.push({ kind: "m", from, to, f: "", hot });
      else if (e.dataset.fs) for (const f of e.dataset.fs.split(" ")) lines.push({ kind: "f", from, to, f, hot });
    }
    return { nodes, lines, crossing, drawn };
  });
}
const rowText = async (page, step, f) => ((await card(page).locator(`.hc-gn[data-step="${step}"] .hc-gr[data-f="${f}"]`).textContent().catch(() => "")) || "").replace(/\s+/g, " ").trim();
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await page.evaluate(() => { try { for (const k of ["view", "folded", "library", "fit"]) localStorage.removeItem("graph.card." + k); } catch (e) {} });
  await notebook(page, [ROOM, "kitchen: Room: { w: 3, h: 4 }", "squares: [n * n for n in 0..];\nfirst100: squares[..100]", "deep: { a: { b: { c: { d: 1, e: 2 } } }, xs: [1, 2] }",
    "Calibration: { offset: Int, gain: Rational }", "/// One channel: a calibration and a count in, a volt out.\nchannel: { cal: Calibration, count: Int32, volts: (count - cal.offset) * cal.gain };\nchannel.volts + 1"]);

  // ---- Fields: flat
  await hover(page, "kitchen");
  let t = await text(page);
  check(t.includes("kitchen") && t.includes("Room") && t.includes("known"), `kitchen: one header line, its name, the set it narrows and where it stands (${t.slice(0, 80)})`);
  check(t.includes("A room: its width and height"), "kitchen: the first sentence of the doc");
  const r1 = await rows(page);
  check(r1.some(x => /^area\s*12/.test(x.replace(":", ""))) && r1.some(x => /^w\s*3/.test(x.replace(":", ""))) && r1.length === 3, `kitchen: every field, one row each (${r1.join(" | ")})`);
  check(!/from the library|computed|Given/.test(t) && await card(page).locator(".hc-div, .hc-sec, .hc-levels, hr").count() === 0, "kitchen: no sections, no rules, no levels");
  const from = await card(page).locator(".hc-row", { hasText: "area" }).locator(".hc-from").textContent();
  check(/Room/.test(from) && /cell 1/.test(from), `kitchen: where area is written, faint, on its row (${from})`);
  await shot(page, "flat-kitchen");
  await pin(page);
  // ---- Flow
  await view(page, "flow");
  let g = await graph(page);
  const x = n => g.nodes.find(k => k.name === n)?.box.l ?? NaN;
  check(g.nodes.map(n => n.name).sort().join(",") === ",Room,kitchen" && x("") < x("kitchen") && x("kitchen") < x("Room"), `kitchen flow: the value, then kitchen, then Room, left to right (${g.nodes.map(n => n.name + "@" + Math.round(n.box.l))})`);
  const lines = k => g.lines.filter(l => l.kind === k).map(l => `${l.from}>${l.to}${l.f ? "." + l.f : ""}`).sort().join(" ");
  check(lines("m") === "Room>kitchen kitchen>", `kitchen flow: Room to kitchen, kitchen to the value (${lines("m")})`);
  check(lines("f") === "Room>.area Room>kitchen.h Room>kitchen.w kitchen>.h kitchen>.w", `kitchen flow: a line for each statement of a field, to the nearer one or the value (${lines("f")})`);
  check((await rowText(page, "kitchen", "w")) === "w: 3," && (await rowText(page, "Room", "area")) === "area: w * h,", `kitchen flow: each step as written (${await rowText(page, "kitchen", "w")} / ${await rowText(page, "Room", "area")})`);
  check(g.crossing.length === 0, `kitchen flow: no line crosses a struct (${g.crossing})`);
  check(g.drawn.length === 0, `kitchen flow: at rest only the lines between the steps are drawn (${JSON.stringify(g.drawn)})`);
  const boxes = JSON.stringify(g.nodes.map(n => n.box));
  await card(page).locator(".hc-gv .hc-row[data-f='w']").hover(); await page.waitForTimeout(150);
  g = await graph(page);
  check(g.drawn.length > 0 && g.drawn.every(l => l.f.split(" ").includes("w")) && g.drawn.filter(l => l.tap).length === 2, `kitchen flow: hovering w draws w's lines and nothing else (${JSON.stringify(g.drawn)})`);
  check(JSON.stringify(g.nodes.map(n => n.box)) === boxes, "kitchen flow: drawing them moves no struct");
  check(g.lines.filter(l => l.hot && l.f === "w").map(l => l.from + ">" + l.to).sort().join(" ") === "Room>kitchen kitchen>" && await card(page).locator(".hc-gtap.hot").count() === 2, `kitchen flow: hovering w lights its path (${g.lines.filter(l => l.hot).map(l => l.from + ">" + l.to)})`);
  await shot(page, "flow-kitchen");
  await card(page).locator('.hc-gtools [data-fold="Room"]').click(); await laid(page);
  check(await card(page).locator(".hc-gn.folded").count() === 1 && /Room: \{\.\.\}/.test(await card(page).locator(".hc-gn.folded .hc-gh").textContent()), "kitchen flow: Room folded to one line");
  check((await graph(page)).lines.filter(l => l.kind === "f" && l.from === "Room").length === 3, "kitchen flow: a folded step's lines start at its head");
  await page.keyboard.press("Escape");
  await hover(page, "kitchen"); await laid(page);
  check(await card(page).locator(".hc-gn.folded").count() === 1 && await card(page).locator('[data-view="flow"][aria-selected="true"]').count() === 1, "the view and the folded step are kept for the next card");
  await pin(page);
  await card(page).locator('.hc-gtools [data-fold="Room"]').click(); await laid(page);
  await view(page, "flat");
  await page.mouse.move(5, 890); await page.waitForTimeout(900);
  check(await card(page).isVisible(), "a pinned card stays when the pointer leaves");
  await page.keyboard.press("Escape"); await page.waitForTimeout(300);
  check(!(await card(page).isVisible()), "Esc closes it");

  // ---- a definition: its fields as sets
  await hover(page, "Room");
  t = await body(page);
  check(/w:?\s*Int32/.test(t) && /h:?\s*Int32/.test(t), `Room: a field nobody narrowed is its set (${t})`);
  await page.keyboard.press("Escape");

  // ---- a list of 100, an endless one
  await hover(page, "first100");
  t = await body(page);
  check((await rows(page)).length === 100 && t.includes("9801"), `first100: a row each, the last 9801 (${(await rows(page)).length})`);
  check((await text(page)).includes("100 members"), "first100: the chip gives the length");
  await page.keyboard.press("Escape");
  await hover(page, "squares");
  t = await text(page);
  check(t.includes("no end is known: 1 000 members shown"), `squares: stops at 1 000 members and says so (${t.slice(0, 100)})`);
  await pin(page);
  await card(page).locator("[data-more]").click(); await settle(page);
  check((await text(page)).includes("2 000 members shown"), "squares: ↓ shows the next 1 000");
  await page.keyboard.press("Escape");

  // ---- nested values open in place; drill in; copy
  await hover(page, "deep");
  await pin(page);
  check(/^▸\s*a\s*\{\.\.\}(\s|$)/.test((await rows(page))[0]) && (await rows(page)).some(x => /^▸\s*xs\s*\[2 items\](\s|$)/.test(x)), `deep: a nested value is closed and short, {..} and [2 items] (${(await rows(page)).join(" | ")})`);
  const aTitle = await card(page).locator(".hc-row[data-p='a'] .hc-v").getAttribute("title");
  check(aTitle.includes("{ b: { c: { d: 1, e: 2 } } }"), `deep: the whole value on hover (${aTitle})`);
  await shot(page, "flat-deep");
  await view(page, "flow"); await shot(page, "flow-deep");
  const deepCells = await card(page).locator(".hc-gr").allTextContents();
  check(deepCells.some(x => /a: \{\.\.\}/.test(x)) && !deepCells.some(x => x.includes("b:")), `deep flow: what a step says is short too (${deepCells.join(" | ")})`);
  const dg = await graph(page);
  check(dg.nodes.length === 2 && dg.lines.filter(l => l.kind === "m").length === 1 && dg.lines.filter(l => l.kind === "f").length === 2 && await card(page).locator("[data-lib]").count() === 0, `deep flow: one step, its line to the value and a line for each field; no library to hide (${JSON.stringify(dg.lines)})`);
  await view(page, "flat");
  await card(page).locator(".hc-row[data-p='a'] .hc-tw").click(); await page.waitForTimeout(300);
  check((await rows(page)).some(x => /^▸\s*b/.test(x)), `deep: its arrow opens it in place (${(await rows(page)).join(" | ")})`);
  await page.keyboard.press("ArrowDown"); await page.keyboard.press("ArrowRight"); await page.waitForTimeout(300);
  check((await rows(page)).some(x => /^▸\s*c/.test(x)), "deep: → opens the row selected");
  await page.keyboard.press("Enter"); await settle(page);
  t = await text(page);
  check(/deep\s*›\s*a\s*›\s*b/.test(t), `deep: Enter makes the value the subject, with a path at the top (${t.slice(0, 60)})`);
  await page.keyboard.press("Backspace"); await settle(page);
  check(!(await text(page)).includes("›"), "deep: Backspace goes back up");
  await page.keyboard.press("c"); await page.waitForTimeout(1500);
  const copied = await page.evaluate(() => window.__copied || "");
  check(copied.includes("a: { b: { c: { d: 1, e: 2 } } },"), `C copies the value in full as language text (${JSON.stringify(copied)})`);
  await page.keyboard.press("Escape");

  // ---- a value that waits
  await hover(page, "channel", 1);
  t = await text(page);
  check(t.includes("waits for cal, count") && /cal:?\s*Calibration/.test(await body(page)), `channel: waits for its inputs, each shown as its set (${t.slice(0, 160)})`);
  await shot(page, "flat-channel");
  await page.keyboard.press("Escape").catch(() => {});

  // ---- Alt+Enter pins the card at the caret
  const ta = page.locator(".cell .cm-content").nth(1);
  await ta.click(); await page.keyboard.press("Home");
  await page.keyboard.press("Alt+Enter"); await page.waitForTimeout(2500);
  check(await card(page).isVisible() && (await card(page).getAttribute("data-pinned")) === "1", "Alt+Enter pins the card at the caret");
  await page.keyboard.press("Escape");
  check(errors.length === 0, `desktop: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- Events 7: a handler with `states` and `events`, running
async function thermostat(page) {
  await page.selectOption("#examples", "ev-thermostat");
  let frame = null;
  for (let i = 0; i < 240 && !frame; i++) {
    for (const f of page.frames()) if (f !== page.mainFrame() && await f.$("button").catch(() => null)) { frame = f; break; }
    if (!frame) await page.waitForTimeout(500);
  }
  return frame;
}
async function hoverHall(page) {
  await page.evaluate(() => { const c = [...document.querySelectorAll(".cell")].find(d => /hall: Thermostat/.test(d.textContent)); c?.scrollIntoView({ block: "center" }); });
  await page.waitForTimeout(500);
  const k = await page.evaluate(() => { let n = 0; for (const pre of document.querySelectorAll(".cell .ed .cm-content")) { const t = pre.textContent; const re = /(^|[^\w])hall(?![\w])/g; let m; while ((m = re.exec(t))) { if (t.slice(m.index + m[1].length).startsWith("hall: Thermostat")) return n; n++; } } return 0; });
  await hover(page, "hall", k);
  await page.waitForTimeout(1500);
}
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await page.evaluate(() => { try { for (const k of ["view", "folded", "library", "fit"]) localStorage.removeItem("graph.card." + k); } catch (e) {} });
  const frame = await thermostat(page);
  check(!!frame, "Events 7: the page is shown");
  if (frame) {
    // while compiling, before any event
    await hoverHall(page);
    let b = await body(page);
    check(/states:?\s*\[Self; _\]/.test(b) && !/states: \[\{/.test(b), `hall: states is [Self; _], not written again (${b.slice(0, 400)})`);
    check(!/: \?/.test(b) && !/\?,/.test(b), "hall: no field is ?");
    check(/events/.test(b) && /inner/.test(b) && /heating/.test(b) && /content_type/.test(b), "hall: every field, the library's among them");
    check(!/r"\(\?/.test(b) && /html:?\s*(f"<|Str)/.test(b), `hall: html is the texts it is, no regex (${(await row(page, "html")) || ""})`);
    check(!/9223372036854775807|worked out a member at a time/.test(b), "hall: no long bound, no phrase for a list");
    check(/inner:?\s*\[(\.\.|\d+ items)\]/.test(b) && !/inner:?\s*\[\{ /.test(b), `hall: inner is short, [6 items] (${await row(page, "▸ inner")})`);
    await shot(page, "flat-hall");
    await pin(page);
    // the flow: two lines of steps meeting in hall
    await view(page, "flow");
    let g = await graph(page);
    const x = n => g.nodes.find(k => k.name === n)?.box.l ?? NaN;
    check(x("") < x("hall") && x("hall") < x("Thermostat") && x("hall") < x("Div") && x("Thermostat") < x("EventHandler") && x("Div") < x("Element"),
      `hall flow: the value leftmost, hall, then Thermostat and div, then EventHandler and Element (${g.nodes.map(n => n.name + "@" + Math.round(n.box.l))})`);
    const merge = g.lines.filter(l => l.kind === "m").map(l => `${l.from}>${l.to || "value"}`).sort().join(" ");
    check(merge === "Div>hall Element>Div EventHandler>Thermostat Html>Element Thermostat>hall hall>value", `hall flow: a line from each step to each step it narrows (${merge})`);
    const fields = await card(page).locator(".hc-gv .hc-row[data-f]").evaluateAll(rs => rs.map(r => r.dataset.f));
    const toValue = new Set(g.lines.filter(l => l.kind === "f" && !l.to).map(l => l.f));
    check(fields.length >= 17 && fields.every(f => toValue.has(f)), `hall flow: every field of the value has a line to its row (${fields.filter(f => !toValue.has(f))})`);
    const again = g.lines.filter(l => l.kind === "f" && l.to).map(l => `${l.from}>${l.to}.${l.f}`).sort().join(" ");
    check(/Element>Div\.element/.test(again), `hall flow: a field narrowed again has a line from the farther statement to the nearer (${again})`);
    check(g.crossing.length === 0, `hall flow: no line crosses a struct (${g.crossing})`);
    check(g.drawn.length === 0, `hall flow: at rest no field line is drawn, only the five between the steps (${g.drawn.length})`);
    check(!(await card(page).locator(".hc-gr").allTextContents()).some(x => /\{ [a-z_]+: .*\{/.test(x)), "hall flow: nothing nested written out in a step");
    check(/target: match event \{\.\.\}/.test(await rowText(page, "Thermostat", "target")), `hall flow: target is Thermostat's, short (${await rowText(page, "Thermostat", "target")})`);
    const hi = await card(page).locator('.hc-gn[data-step="EventHandler"] .hc-gr[data-f="states"]').evaluate(x => [x.textContent, x.title]).catch(() => ["", ""]);
    check(/states: \[\.\.\]/.test(hi[0]) && hi[1].includes("..self"), `hall flow: states is EventHandler's, short, the whole on hover (${hi})`);
    check(/^▾\s*hall: Thermostat: Div: \{/.test((await card(page).locator('.hc-gn[data-step="hall"] .hc-gh').textContent()).trim()), "hall flow: hall's head as written");
    await card(page).locator(".hc-gv .hc-row[data-f='element']").hover(); await page.waitForTimeout(150);
    g = await graph(page);
    check(g.lines.filter(l => l.hot && l.f === "element").map(l => `${l.from}>${l.to || "value"}`).sort().join(" ") === "Div>value Element>Div" && await card(page).locator(".hc-gtap.hot").count() === 2, `hall flow: hovering element lights its whole path (${g.lines.filter(l => l.hot).map(l => l.from + ">" + l.to + "." + l.f)})`);
    check(await card(page).locator(".hc-gr.hot").count() === 2, "hall flow: and its two statements");
    check(g.drawn.length > 0 && g.drawn.every(l => l.f.split(" ").includes("element")), `hall flow: only element's lines are drawn (${JSON.stringify(g.drawn)})`);
    await card(page).locator('.hc-gn[data-step="Thermostat"] .hc-gh').hover(); await page.waitForTimeout(150);
    g = await graph(page);
    // (Thermostat says `target`, `reading` and `heating`, none of which EventHandler says: it no
    // longer writes `events`, since it takes the kinds its `match event` names (question 134), so
    // its lines go out, to the value, and none comes in from EventHandler)
    check(g.drawn.length > 0 && g.drawn.every(l => l.from === "Thermostat" || l.to === "Thermostat") && g.drawn.some(l => l.from === "Thermostat" && l.to === ""), `hall flow: hovering a step draws the lines of the fields it says (${[...new Set(g.drawn.map(l => l.from + ">" + l.to))]})`);
    await card(page).locator(".hc-gv .hc-row[data-f='element']").hover(); await page.waitForTimeout(150);
    await shot(page, "flow-hall");
    await card(page).locator("[data-lib]").click(); await laid(page);
    g = await graph(page);
    check(g.nodes.map(n => n.name).sort().join(",") === ",Thermostat,hall", `hall flow: the library's steps hidden (${g.nodes.map(n => n.name)})`);
    await shot(page, "flow-hall-no-library");
    await page.keyboard.press("l"); await laid(page);
    // (the value, hall, Thermostat and div, EventHandler and Element, Html)
    check((await graph(page)).nodes.length === 7, "hall flow: L shows them again");
    // the keyboard: ↓ selects a row and lights its field's lines
    await card(page).focus(); await page.keyboard.press("ArrowDown"); await page.keyboard.press("ArrowDown"); await page.waitForTimeout(150);
    check((await graph(page)).lines.some(l => l.hot) && await card(page).locator(".hc-gv .hc-row.sel.hot").count() === 1, "hall flow: ↓ lights the selected field's lines");
    await view(page, "flat");
    await page.keyboard.press("Escape");
  }
  check(errors.length === 0, `Events 7: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- a handler given what it heard: `states` are the value one and two steps ago, each opening on demand
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await notebook(page, ["Push: { id };\nDoor: EventHandler: { event: Init | Push, pushes: events.len };", "front: Door: { events: [Push, Push] }"]);
  await hover(page, "front");
  let b = await body(page);
  check(/states:?\s*\[2 items\]/.test(b) && /pushes:?\s*2/.test(b), `front: states is [2 items] (${b.slice(0, 300)})`);
  await shot(page, "flat-door");
  await pin(page);
  await card(page).locator(".hc-row[data-p='states'] .hc-tw").click(); await settle(page);
  const hs = (await rows(page)).filter(x => /^▸\s*\d\s*Self/.test(x));
  check(hs.length === 2, `front: states opens to its two members, each Self (${(await rows(page)).slice(0, 12).join(" | ")})`);
  await card(page).locator(".hc-row[data-p='state'] .hc-tw").click(); await settle(page);
  b = await body(page);
  check(/pushes:?\s*1/.test(b) && /states:?\s*\[1 items?\]/.test(b), `front: state opens on demand: the door one push ago (${b.slice(0, 500)})`);
  await shot(page, "flat-door-states-open");
  await view(page, "flow");
  await shot(page, "flow-door");
  await view(page, "flat");
  await page.keyboard.press("Escape");
  check(errors.length === 0, `Events 7: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- a phone: a tap places the caret, the ⓘ beside the name there opens the card pinned, as
// a sheet across the bottom; and dark mode
async function tapInfo(page, x, y) {
  await page.touchscreen.tap(x, y); await page.waitForTimeout(1200);
  const b = await page.evaluate(() => { const b = document.getElementById("capinfo"); if (!b || b.hidden) return null; const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; });
  const none = !(await card(page).isVisible());
  if (b) await page.touchscreen.tap(b.x, b.y);
  return { none, info: !!b };
}
for (const scheme of ["light", "dark"]) {
  const phone = scheme === "light";
  const { ctx, page, errors } = await open(phone ? { width: 390, height: 844 } : { width: 1300, height: 900 }, scheme);
  if (phone) {
    const frame = await thermostat(page);
    check(!!frame, "phone: Events 7 is shown");
    await page.evaluate(() => { const c = [...document.querySelectorAll(".cell")].find(d => /hall: Thermostat/.test(d.textContent)); c?.scrollIntoView({ block: "center" }); });
    await page.waitForTimeout(800);
    const k = await page.evaluate(() => { let n = 0; for (const pre of document.querySelectorAll(".cell .ed .cm-content")) { const t = pre.textContent; const re = /(^|[^\w])hall(?![\w])/g; let m; while ((m = re.exec(t))) { if (t.slice(m.index + m[1].length).startsWith("hall: Thermostat")) return n; n++; } } return 0; });
    // a value after ⟶ tapped: no card (a touch screen opens one by the ⓘ only)
    await page.waitForSelector(".hint .hn", { state: "attached", timeout: 30000 }).catch(() => {});
    const hn = await page.evaluate(async () => { const h = document.querySelector(".hint .hn"); if (!h) return null; h.scrollIntoView({ block: "center" }); await new Promise(r => setTimeout(r, 400)); const r = h.getBoundingClientRect(); return { x: r.left + Math.min(20, r.width / 2), y: r.top + r.height / 2 }; });
    if (hn) { await page.touchscreen.tap(hn.x, hn.y); await page.waitForTimeout(1500); }
    check(!!hn && !(await card(page).isVisible()), `phone: a tap on a value after ⟶ opens no card (${JSON.stringify(hn)}, ${await card(page).isVisible()})`);
    await page.evaluate(() => { const c = [...document.querySelectorAll(".cell")].find(d => /hall: Thermostat/.test(d.textContent)); c?.scrollIntoView({ block: "center" }); });
    await page.waitForTimeout(800);
    const at = await wordAt(page, "hall", k);
    const t = await tapInfo(page, at.x, at.y); await page.waitForTimeout(4000);
    check(t.none && t.info, "phone: a tap on hall opens no card, and an ⓘ is beside it");
    const c = card(page);
    const box = await c.boundingBox().catch(() => null);
    check(await c.isVisible() && (await c.getAttribute("data-pinned")) === "1" && box && box.width >= 380 && Math.abs(box.y + box.height - 844) < 3, `phone: the ⓘ opens the card pinned, as a sheet across the bottom (${JSON.stringify(box)})`);
    check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "phone: nothing scrolls sideways");
    await shot(page, "phone-flat-hall");
    await card(page).locator('[data-view="flow"]').tap(); await laid(page);
    check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "phone flow: the page does not scroll sideways (the steps scroll inside the card)");
    check(await card(page).locator(".hc-gn").count() === 6 && await card(page).locator(".hc-gwrap").evaluate(w => w.scrollWidth > w.clientWidth), "phone flow: the steps are there, and scroll inside the card");
    await shot(page, "phone-flow-hall");
    await card(page).locator("[data-fit]").tap(); await page.waitForTimeout(300);
    check(await card(page).locator(".hc-gwrap").evaluate(w => w.scrollWidth <= w.clientWidth + 1), "phone flow: fit puts every step in the card's width");
    await shot(page, "phone-flow-hall-fit");
    await card(page).locator("[data-fit]").tap(); await page.waitForTimeout(200);
    // a door given what it heard, and a plain struct, both views
    await page.keyboard.press("Escape").catch(() => {});
    await card(page).locator('[data-view="flat"]').tap().catch(() => {});
    await notebook(page, ["Push: { id };\nDoor: EventHandler: { event: Init | Push, pushes: events.len };", "front: Door: { events: [Push, Push] }", "deep: { a: { b: { c: { d: 1, e: 2 } } }, xs: [1, 2], name: \"a name long enough to be cut short at the edge of a phone\" }"]);
    for (const w of ["front", "deep"]) {
      await page.keyboard.press("Escape").catch(() => {});
      await page.waitForTimeout(300);
      const p = await wordAt(page, w);
      if (!p) { check(false, `phone: found ${w}`); continue; }
      await tapInfo(page, p.x, p.y); await page.waitForTimeout(4000);
      check(await card(page).isVisible(), `phone: ${w}'s card is shown`);
      if (await card(page).locator('[data-view="flat"][aria-selected="false"]').count()) { await card(page).locator('[data-view="flat"]').tap(); await page.waitForTimeout(500); }
      check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), `phone ${w}: nothing scrolls sideways`);
      await shot(page, `phone-flat-${w}`);
      await card(page).locator('[data-view="flow"]').tap(); await laid(page);
      await shot(page, `phone-flow-${w}`);
      await card(page).locator('[data-view="flat"]').tap(); await page.waitForTimeout(300);
    }
  } else {
    await notebook(page, [ROOM, "kitchen: Room: { w: 3, h: 4 }"]);
    await hover(page, "kitchen");
    const colors = await card(page).evaluate(c => [getComputedStyle(c).backgroundColor, getComputedStyle(c).color]);
    const lum = s => { const [r, g, b] = s.match(/\d+/g).map(Number); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    check(lum(colors[0]) < 60 && lum(colors[1]) > 180, `dark: the card is dark with light text (${colors.join(" / ")})`);
    await pin(page);
    await view(page, "flow");
    await shot(page, "dark-flow-kitchen");
  }
  check(errors.length === 0, `${scheme}: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

await browser.close();
console.log(failed ? `${failed} FAILED` : "all ok");
process.exit(failed ? 1 : 0);
