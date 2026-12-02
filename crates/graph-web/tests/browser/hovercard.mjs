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
//   its caret on the left; a value that holds itself (`history`) is not written again, and
//   opens on demand; no column grows with what is nested;
// - a set of texts a template writes reads as the texts it is (`f"<div>…{Str}…"`), never a
//   regex; a length is `Int64: >= 0`;
// - Flow: a column for each step, read right to left: the value, the program's definitions
//   nearest first, then the library's, the most general rightmost; each field
//   said at a step marked there, the one that narrows it last most; a step hidden and shown
//   again, kept in the browser with the view;
// - a list of 100, an endless one stopping at 1 000 members and ↓ showing more;
// - a value that waits says for what;
// - Events 7's `hall` (an `EventHandler` and a `Component`): every field, `history: [Self; _]`,
//   no `?`; its flow from `hall` to `EventHandler`; a door given what it heard: its history's
//   members `Self`, each opening on demand (the running program's card: `tests/all/inspect.rs`);
// - Enter makes a value the subject with a path at the top, Backspace goes back; C copies;
// - a click pins the card, Esc closes it; Alt+Enter pins it at the caret;
// - on a phone a tap opens it pinned as a sheet, both views fit without the page scrolling
//   sideways; dark mode is legible; nothing throws.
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
async function view(page, v) { await card(page).locator(`[data-view="${v}"]`).click(); await page.waitForTimeout(300); }
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await page.evaluate(() => { try { localStorage.removeItem("graph.card.view"); localStorage.removeItem("graph.card.hidden"); } catch (e) {} });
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
  const heads = await card(page).locator(".hc-fs b").allTextContents();
  check(heads.join(",") === "kitchen,Room", `kitchen flow: the steps right to left, kitchen then Room (${heads})`);
  const wCells = await card(page).locator(".hc-row", { hasText: /^w/ }).locator(".hc-fc.said").count();
  const wWins = await card(page).locator(".hc-row[data-p='w'] .hc-fc.wins").textContent().catch(() => "");
  check(wWins.trim() === "3", `kitchen flow: w is said where it is narrowed, kitchen's 3 the last (${wWins})`);
  const areaRoom = await card(page).locator(".hc-row[data-p='area'] .hc-fc.said").allTextContents();
  check(areaRoom.length === 1 && areaRoom[0].includes("w * h"), `kitchen flow: area is Room's w * h (${areaRoom})`);
  await shot(page, "flow-kitchen");
  await card(page).locator('[data-hide="Room"]').click(); await page.waitForTimeout(300);
  check(await card(page).locator(".hc-fs.hidden").count() === 1, "kitchen flow: Room's column hidden");
  await page.keyboard.press("Escape");
  await hover(page, "kitchen");
  check(await card(page).locator(".hc-fs.hidden").count() === 1 && await card(page).locator('[data-view="flow"][aria-selected="true"]').count() === 1, "the view and the hidden step are kept for the next card");
  await pin(page);
  await card(page).locator('[data-show="Room"]').click(); await page.waitForTimeout(300);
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
  const deepCells = await card(page).locator(".hc-fc.said").allTextContents();
  check(deepCells.some(x => x === "{..}") && !deepCells.some(x => x.includes("b:")), `deep flow: what a step says is short too (${deepCells.join(" | ")})`);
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

// ---- Events 7: a handler with `history` and `received`, running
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
  await page.evaluate(() => { try { localStorage.removeItem("graph.card.view"); localStorage.removeItem("graph.card.hidden"); } catch (e) {} });
  const frame = await thermostat(page);
  check(!!frame, "Events 7: the page is shown");
  if (frame) {
    // while compiling, before any event
    await hoverHall(page);
    let b = await body(page);
    check(/history:?\s*\[Self; _\]/.test(b) && !/history: \[\{/.test(b), `hall: history is [Self; _], not written again (${b.slice(0, 400)})`);
    check(!/: \?/.test(b) && !/\?,/.test(b), "hall: no field is ?");
    check(/received/.test(b) && /view/.test(b) && /heating/.test(b) && /content_type/.test(b), "hall: every field, the library's among them");
    check(!/r"\(\?/.test(b) && /html:?\s*(f"<|Str)/.test(b), `hall: html is the texts it is, no regex (${(await row(page, "html")) || ""})`);
    check(!/9223372036854775807|worked out a member at a time/.test(b), "hall: no long bound, no phrase for a list");
    check(/view:?\s*\{\.\.\}/.test(b) && !/view:?\s*\{ /.test(b), `hall: view is {..} (${await row(page, "▸ view")})`);
    await shot(page, "flat-hall");
    await pin(page);
    // the flow, right to left
    await view(page, "flow");
    const heads = await card(page).locator(".hc-fs b").allTextContents();
    // (`hall: Thermostat: Component: { … }`: Thermostat's steps, then Component's, then hall's)
    check(heads.join(" ← ") === "hall ← Thermostat ← Component ← Html ← EventHandler", `hall flow: the value, the program's nearest first, then the library's, EventHandler rightmost (${heads.join(" ← ")})`);
    // no column grows with what is nested: each is at most its cap wide
    const widths = await card(page).locator(".hc-fh > *").evaluateAll(xs => xs.map(x => Math.round(x.getBoundingClientRect().width)));
    check(widths.every(w => w <= 260), `hall flow: no column wider than its cap (${widths.join(", ")})`);
    const cells = await card(page).locator(".hc-fc.said").allTextContents();
    check(!cells.some(x => /\{ [a-z_]+: .*\{/.test(x)), `hall flow: nothing nested written out in a step's cell (${cells.filter(x => x.includes("{")).join(" | ")})`);
    const tg = await card(page).locator(".hc-row[data-p='target'] .hc-fc.said").allTextContents();
    check(tg.length === 1 && tg[0].includes("match receive"), `hall flow: target is narrowed in Thermostat (${tg})`);
    const hi = await card(page).locator(".hc-row[data-p='history'] .hc-fc.said").evaluateAll(xs => xs.map(x => [x.textContent, x.title]));
    check(hi.length === 1 && hi[0][0].startsWith("[..]") && hi[0][1].includes("..h"), `hall flow: history is EventHandler's, short, the whole on hover (${hi})`);
    const wv = await card(page).locator(".hc-row[data-p='view'] .hc-fc.said").count();
    check(wv === 2 && await card(page).locator(".hc-row[data-p='view'] .hc-fc.wins").count() === 1, "hall flow: view is said by Component and narrowed by hall, hall's the last");
    await shot(page, "flow-hall");
    for (const n of ["Html", "EventHandler"]) { await card(page).locator(`[data-hide="${n}"]`).click(); await page.waitForTimeout(300); }
    check(await card(page).locator(".hc-fs.hidden").count() === 2, "hall flow: two steps hidden");
    await shot(page, "flow-hall-hidden");
    for (const n of ["Html", "EventHandler"]) { await card(page).locator(`[data-show="${n}"]`).click(); await page.waitForTimeout(300); }
    await view(page, "flat");
    await page.keyboard.press("Escape");
  }
  check(errors.length === 0, `Events 7: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- a handler given what it heard: `history` is the value itself, each step opening on demand
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await notebook(page, ["Push: { id };\nDoor: EventHandler: { receive: None | Push, pushes: received.len };", "front: Door: { received: [Push, Push] }"]);
  await hover(page, "front");
  let b = await body(page);
  check(/history:?\s*\[3 items\]/.test(b) && /pushes:?\s*2/.test(b), `front: history is [3 items] (${b.slice(0, 300)})`);
  await shot(page, "flat-door");
  await pin(page);
  await card(page).locator(".hc-row[data-p='history'] .hc-tw").click(); await settle(page);
  const hs = (await rows(page)).filter(x => /^▸\s*\d\s*Self/.test(x));
  check(hs.length === 3, `front: history opens to its three members, each Self (${(await rows(page)).slice(0, 12).join(" | ")})`);
  await card(page).locator(".hc-row[data-p='history[1]'] .hc-tw").click(); await settle(page);
  b = await body(page);
  check(/pushes:?\s*1/.test(b) && /history:?\s*\[2 items\]/.test(b), `front: history[1] opens on demand: the door one push ago (${b.slice(0, 500)})`);
  await shot(page, "flat-door-history-open");
  await view(page, "flow");
  await shot(page, "flow-door");
  await view(page, "flat");
  await page.keyboard.press("Escape");
  check(errors.length === 0, `Events 7: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- a phone: a tap opens the card pinned, as a sheet across the bottom; and dark mode
for (const scheme of ["light", "dark"]) {
  const phone = scheme === "light";
  const { ctx, page, errors } = await open(phone ? { width: 390, height: 844 } : { width: 1300, height: 900 }, scheme);
  if (phone) {
    const frame = await thermostat(page);
    check(!!frame, "phone: Events 7 is shown");
    await page.evaluate(() => { const c = [...document.querySelectorAll(".cell")].find(d => /hall: Thermostat/.test(d.textContent)); c?.scrollIntoView({ block: "center" }); });
    await page.waitForTimeout(800);
    const k = await page.evaluate(() => { let n = 0; for (const pre of document.querySelectorAll(".cell .ed .cm-content")) { const t = pre.textContent; const re = /(^|[^\w])hall(?![\w])/g; let m; while ((m = re.exec(t))) { if (t.slice(m.index + m[1].length).startsWith("hall: Thermostat")) return n; n++; } } return 0; });
    const at = await wordAt(page, "hall", k);
    await page.touchscreen.tap(at.x, at.y); await page.waitForTimeout(4000);
    const c = card(page);
    const box = await c.boundingBox().catch(() => null);
    check(await c.isVisible() && (await c.getAttribute("data-pinned")) === "1" && box && box.width >= 380 && Math.abs(box.y + box.height - 844) < 3, `phone: a tap opens the card pinned, as a sheet across the bottom (${JSON.stringify(box)})`);
    check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "phone: nothing scrolls sideways");
    await shot(page, "phone-flat-hall");
    await card(page).locator('[data-view="flow"]').tap(); await page.waitForTimeout(600);
    check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "phone flow: the page does not scroll sideways (the steps scroll inside the card)");
    check(await card(page).locator(".hc-fs").count() >= 3, "phone flow: the steps are there");
    await shot(page, "phone-flow-hall");
    // a door given what it heard, and a plain struct, both views
    await page.keyboard.press("Escape").catch(() => {});
    await card(page).locator('[data-view="flat"]').tap().catch(() => {});
    await notebook(page, ["Push: { id };\nDoor: EventHandler: { receive: None | Push, pushes: received.len };", "front: Door: { received: [Push, Push] }", "deep: { a: { b: { c: { d: 1, e: 2 } } }, xs: [1, 2], name: \"a name long enough to be cut short at the edge of a phone\" }"]);
    for (const w of ["front", "deep"]) {
      await page.keyboard.press("Escape").catch(() => {});
      await page.waitForTimeout(300);
      const p = await wordAt(page, w);
      if (!p) { check(false, `phone: found ${w}`); continue; }
      await page.touchscreen.tap(p.x, p.y); await page.waitForTimeout(4000);
      check(await card(page).isVisible(), `phone: ${w}'s card is shown`);
      if (await card(page).locator('[data-view="flat"][aria-selected="false"]').count()) { await card(page).locator('[data-view="flat"]').tap(); await page.waitForTimeout(500); }
      check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), `phone ${w}: nothing scrolls sideways`);
      await shot(page, `phone-flat-${w}`);
      await card(page).locator('[data-view="flow"]').tap(); await page.waitForTimeout(600);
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
