// The hover card (headless Chromium, playwright-core): a value printed in full by the compiler
// (`/api/inspect`). Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/hovercard.mjs http://127.0.0.1:8799 [shots-dir]
//
// It checks
// - each level (1 Given, 2 + Computed, 3 + Library, 4 All) with its count, the computed field
//   under its line with its formula and the definition it is written in;
// - depth: − and +, a fold that says its size, a click on a fold opening it alone;
// - a list of 100 packed into lines with positions in the gutter, and an endless one stopping
//   at 1 000 members, saying so, ↓ showing the next 1 000;
// - a value that waits says for what; an input shows its set;
// - Events 3 after "want 22°" and "the room reads 23°": the card says what the page says
//   (target 22, temperature 23, heating false), a dot and "was 18" on what the last event
//   changed; T while compiling, H the history newest first, `,` a step back;
// - Enter makes a value the subject with a path at the top, Backspace goes back;
// - a click pins the card (it stays when the pointer leaves), Esc closes it; Alt+Enter pins it
//   at the caret; there is no separate peek;
// - C copies the value in full as language text;
// - on a phone a tap opens it pinned as a sheet across the bottom; dark mode is legible;
// - nothing throws.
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
  await page.waitForFunction(() => { const c = document.getElementById("hovercard"); return c && !c.hidden && c.querySelector(".hc-levels, .hc-foot"); }, null, { timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(300);
  return at;
}
// pins the card under the pointer: a click inside it
async function pin(page) {
  await card(page).locator(".hc-head").click();
  await page.waitForTimeout(200);
}
const body = async page => (await card(page).locator(".hc-body").textContent().catch(() => "")) || "";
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
  await page.screenshot({ path: `${shots}/after-${name}.png`, clip });
}

const ROOM = "/// A room: its width and height, and the area they make.\nRoom: { w: Int32, h: Int32, area: w * h }";
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await notebook(page, [ROOM, "kitchen: Room: { w: 3, h: 4 }", "squares: [n * n for n in 0..];\nfirst100: squares[..100]", "deep: { a: { b: { c: { d: 1, e: 2 } } }, xs: [1, 2] }",
    "Calibration: { offset: Int, gain: Rational }", "/// One channel: a calibration and a count in, a volt out.\nchannel: { cal: Calibration, count: Int32, volts: (count - cal.offset) * cal.gain };\nchannel.volts + 1",
    "calibration: [{ offset: 12, gain: 1.0021 }, { offset: -7, gain: 0.9987 }]"]);

  // ---- the levels, on kitchen
  await hover(page, "kitchen");
  let t = await text(page);
  check(t.includes("kitchen") && t.includes("Room") && t.includes("known"), `kitchen: the header has its name, the set it narrows and where it stands (${t.slice(0, 80)})`);
  check(t.includes("A room: its width and height"), "kitchen: the first sentence of the doc");
  check((await body(page)).includes("area: 12") && t.includes("= w * h") && /Room, cell 1/.test(t), "kitchen: level 2 by default, the computed field with its formula and where it is written");
  check(await card(page).locator(".hc-div").count() === 1, "kitchen: the computed field under a line");
  const counts = await card(page).locator(".hc-levels button").allTextContents();
  check(counts.length === 4 && /Given\s*2/.test(counts[0]) && /Computed\s*1/.test(counts[1]) && /Library\s*0/.test(counts[2]) && /All\s*4/.test(counts[3]), `kitchen: each level with its count (${counts.join(" | ")})`);
  await shot(page, "kitchen-2");
  await pin(page);
  await page.keyboard.press("1"); await settle(page);
  check(!(await body(page)).includes("area") && (await body(page)).includes("h: 4"), "kitchen: 1 shows only what was given");
  await shot(page, "kitchen-1");
  await page.keyboard.press("4"); await settle(page);
  t = await text(page);
  check(t.includes("about the value") && t.includes("set (:type)") && t.includes("what is left") && t.includes("graph") && t.includes("rules"), "kitchen: 4 adds what the compiler knows about the value");
  await shot(page, "kitchen-4");
  // pinned: it stays when the pointer leaves, and Esc closes it
  await page.mouse.move(5, 890); await page.waitForTimeout(900);
  check(await card(page).isVisible(), "a pinned card stays when the pointer leaves");
  await page.keyboard.press("Escape"); await page.waitForTimeout(300);
  check(!(await card(page).isVisible()), "Esc closes it");

  // ---- a struct type
  await hover(page, "Room");
  t = await text(page);
  check(t.includes("a set of structs") && t.includes("input") && t.includes("narrowed in this program") && t.includes("kitchen"), `Room: its fields as sets and the values that narrow it (${t.slice(0, 200)})`);
  await shot(page, "room-struct");
  await page.keyboard.press("Escape");

  // ---- a list of 100, packed with positions, and its library
  await hover(page, "first100");
  const rows = card(page).locator(".hc-body .hc-row");
  const gutter = await card(page).locator(".hc-body .hc-pos").allTextContents();
  check(gutter.length >= 5 && gutter.length < 30 && gutter[0] === "0" && +gutter[1] > 1, `first100: members fill each line, positions in the gutter (${gutter.slice(0, 4).join(",")})`);
  check((await body(page)).includes("9801"), "first100: all 100 members, the last 9801");
  check((await text(page)).includes("100 members"), "first100: the chip gives the length");
  await shot(page, "first100");
  await pin(page);
  await page.keyboard.press("3"); await settle(page);
  t = await text(page);
  check(t.includes("from the library") && t.includes("Cons, graphlang.graph") && t.includes("sum") && t.includes("in the prelude's sets"), `first100 at 3: the library's fields by the struct that writes them, and the prelude's sets (${t.slice(0, 120)})`);
  await shot(page, "first100-library");
  await page.keyboard.press("Escape");

  // ---- a list of structs, and the library's fields with no value, each with why
  await hover(page, "calibration", 1);
  check((await body(page)).includes("{ gain: 1.0021, offset: 12 },"), "calibration: each member on its line, since it fits");
  await shot(page, "calibration-2");
  await pin(page);
  await page.keyboard.press("3"); await settle(page);
  t = await text(page);
  check(t.includes("no value") && t.includes("enumerated") && t.includes("compares member by member"), `calibration at 3: fields with no value say why, == and < lacking said (${t.slice(0, 200)})`);
  await shot(page, "calibration-3");
  await page.keyboard.press("Escape");

  // ---- an endless list stops at 1 000, says so, and ↓ shows more
  await hover(page, "squares");
  t = await text(page);
  check(t.includes("no end is known: 1 000 members shown") && t.includes("1 000+"), `squares: stops at 1 000 members and says so (${t.slice(0, 100)})`);
  const before = (await body(page)).length;
  await pin(page);
  await card(page).locator("[data-more]").click(); await settle(page);
  check((await body(page)).length > before * 1.6 && (await text(page)).includes("2 000 members shown"), "squares: ↓ shows the next 1 000");
  await shot(page, "squares-endless");
  await page.keyboard.press("Escape");

  // ---- depth, folds, drill-in, copy
  await hover(page, "deep");
  await pin(page);
  await page.keyboard.press("-"); await settle(page);
  check(await card(page).locator(".hc-fold").count() >= 1 && /▸ \d+ fields?/.test(await text(page)), "deep: − folds a depth into a chip that gives its size");
  await card(page).locator(".hc-fold").first().click(); await settle(page);
  check((await body(page)).includes("b:"), "deep: a click on a fold opens it alone");
  await page.keyboard.press("+"); await page.keyboard.press("+"); await settle(page);
  check((await text(page)).includes("depth"), "deep: + opens a depth more");
  await page.keyboard.press("ArrowDown"); await page.keyboard.press("ArrowDown"); await page.keyboard.press("Enter"); await settle(page);
  t = await text(page);
  check(/deep\s*›\s*a/.test(t) || t.includes("deep.a"), `deep: Enter makes the value the subject, with a path at the top (${t.slice(0, 60)})`);
  await shot(page, "drill-in");
  await page.keyboard.press("Backspace"); await settle(page);
  check(!(await text(page)).includes("›"), "deep: Backspace goes back up");
  await page.keyboard.press("c"); await page.waitForTimeout(1500);
  const copied = await page.evaluate(() => window.__copied || "");
  check(copied.includes("a: { b: { c: { d: 1, e: 2 } } },") && copied.startsWith("{\n    "), `C copies the value in full as language text (${JSON.stringify(copied)})`);
  await page.keyboard.press("Escape");

  // ---- a value that waits
  await hover(page, "channel", 1);
  t = await text(page);
  check(t.includes("waits for cal, count") && t.includes("Calibration") && t.includes("input"), `channel: waits for its inputs, each shown as its set (${t.slice(0, 160)})`);
  await shot(page, "channel-waits");
  await page.keyboard.press("Escape").catch(() => {});

  // ---- Alt+Enter pins the card at the caret; there is no peek
  const ta = page.locator(".cell .cm-content").nth(1);
  await ta.click(); await page.keyboard.press("Home");
  await page.keyboard.press("Alt+Enter"); await page.waitForTimeout(2500);
  check(await card(page).isVisible() && (await card(page).getAttribute("data-pinned")) === "1", "Alt+Enter pins the card at the caret");
  check(await page.locator("#peek").count() === 0, "the separate peek is gone");
  await page.keyboard.press("Escape");
  check(errors.length === 0, `desktop: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- Events 3: the card agrees with the page
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await page.selectOption("#examples", "ev-machines");
  let frame = null;
  for (let i = 0; i < 240 && !frame; i++) {
    for (const f of page.frames()) if (f !== page.mainFrame() && await f.$("button").catch(() => null)) { frame = f; break; }
    if (!frame) await page.waitForTimeout(500);
  }
  check(!!frame, "Events 3: the page is shown");
  if (frame) {
    await frame.locator("button", { hasText: "want 22" }).click(); await page.waitForTimeout(1500);
    await frame.locator("button", { hasText: "reads 23" }).click(); await page.waitForTimeout(2000);
    const pageText = await frame.locator("body").textContent();
    check(pageText.includes("wanted 22°, measured 23°") && pageText.includes("off"), "Events 3: the page says wanted 22°, measured 23°, off");
    // the word `hall` of its statement
    await page.evaluate(() => { const c = [...document.querySelectorAll(".cell")].find(d => /hall: Thermostat/.test(d.textContent)); c?.scrollIntoView({ block: "center" }); });
    await page.waitForTimeout(500);
    const k = await page.evaluate(() => { let n = 0; for (const pre of document.querySelectorAll(".cell .ed .cm-content")) { const t = pre.textContent; const re = /(^|[^\w])hall(?![\w])/g; let m; while ((m = re.exec(t))) { if (t.slice(m.index + m[1].length).startsWith("hall: Thermostat")) return n; n++; } } return 0; });
    await hover(page, "hall", k);
    await page.waitForTimeout(1500);
    let t = await text(page);
    check(t.includes("now") && t.includes("after 2 events"), `hall: now, after 2 events (${t.slice(0, 120)})`);
    const b = await body(page);
    check(b.includes("target: 22") && b.includes("temperature: 23") && b.includes("heating: false"), `hall: target 22, temperature 23, heating false, as the page says (${b.slice(0, 200)})`);
    check(t.includes("was 18") && (await card(page).locator(".hc-dot").allTextContents()).some(x => x === "•"), "hall: a dot and \"was 18\" on what the newest event changed");
    await shot(page, "hall-now");
    await pin(page);
    await page.keyboard.press("h"); await settle(page);
    t = await text(page);
    const order = ["now", "1 ago", "start"].map(w => t.indexOf(w));
    check(order.every(x => x >= 0) && order[0] < order[1] && order[1] < order[2] && t.includes("Measured") && t.includes("SetTarget"), `hall H: the history newest first, each step with its event (${t.slice(0, 160)})`);
    check(/\bid(, \w+)* never changed/.test(t), "hall H: what never changed is said once");
    await shot(page, "hall-history");
    await page.keyboard.press("h"); await settle(page);
    await page.keyboard.press(","); await settle(page);
    t = await text(page);
    check(t.includes("1 step ago") && (await body(page)).includes("temperature: 18"), `hall ,: the card one step back, and the chip says so (${t.slice(0, 100)})`);
    await page.keyboard.press("."); await settle(page);
    await page.keyboard.press("t"); await settle(page);
    t = await text(page);
    check(t.includes("while compiling") && (await body(page)).includes("target: 20"), `hall T: what is known while compiling (${t.slice(0, 100)})`);
    await shot(page, "hall-compile");
    await page.keyboard.press("Escape");
  }
  check(errors.length === 0, `Events 3: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- Int32 and an operator field, at 3
{
  const { ctx, page, errors } = await open({ width: 1300, height: 900 });
  await notebook(page, ["n: Int32;\nm: n + 1", "/// A point, or a step, in the plane.\nVec2: { x: Rational, y: Rational, add: { left: Vec2, right: Vec2, value: Vec2: { x: left.x + right.x, y: left.y + right.y } } }", "p: Vec2: { x: 1, y: 2 };\nq: Vec2: { x: 10, y: 20 };\nr: p + q"]);
  await hover(page, "Int32");
  await pin(page);
  await page.keyboard.press("3"); await settle(page);
  let t = await text(page);
  check(t.includes("a set") && t.includes("not written in the library yet") && t.includes("abs") && t.includes("number_operators") && t.includes("Add"), `Int32 at 3: what its members have, the gap said, the prelude's sets (${t.slice(0, 200)})`);
  check(t.includes("integers") && t.includes("OrderedRing"), "Int32 at 3: the laws integers promise");
  await shot(page, "int32");
  await page.keyboard.press("Escape");
  // (the page gives `n` the value its editor starts at: T says what m is while compiling)
  await hover(page, "m");
  await pin(page);
  if ((await text(page)).includes("while compiling")) { await page.keyboard.press("t"); await settle(page); }
  check((await text(page)).includes("waits for n"), "m: waits for n");
  await page.keyboard.press("Escape");
  await hover(page, "p");
  t = await text(page);
  check(t.includes("works with") && (await card(page).locator(".hc-sym.yours").allTextContents()).includes("+"), "p: works with +, outlined as its own");
  await shot(page, "vec2-p");
  await pin(page);
  await card(page).locator(".hc-sym.yours").first().click(); await settle(page);
  t = await text(page);
  check(t.includes("reads it") && t.includes("r: p + q") && t.includes("{ x: 11, y: 22 }"), `p: the + symbol opens add, with its use in the program and what it gave (${t.slice(0, 200)})`);
  await shot(page, "vec2-add");
  await page.keyboard.press("Escape");
  check(errors.length === 0, `sets: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- a phone: a tap opens the card pinned, as a sheet across the bottom; and dark mode
for (const scheme of ["light", "dark"]) {
  const phone = scheme === "light";
  const { ctx, page, errors } = await open(phone ? { width: 390, height: 844 } : { width: 1300, height: 900 }, scheme);
  await notebook(page, [ROOM, "kitchen: Room: { w: 3, h: 4 }"]);
  if (phone) {
    const at = await wordAt(page, "kitchen");
    await page.touchscreen.tap(at.x, at.y); await page.waitForTimeout(3000);
    const c = card(page);
    const box = await c.boundingBox().catch(() => null);
    check(await c.isVisible() && (await c.getAttribute("data-pinned")) === "1" && box && box.width >= 380 && Math.abs(box.y + box.height - 844) < 3, `phone: a tap opens the card pinned, as a sheet across the bottom (${JSON.stringify(box)})`);
    check(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "phone: nothing scrolls sideways");
    await shot(page, "phone-sheet");
  } else {
    await hover(page, "kitchen");
    const colors = await card(page).evaluate(c => [getComputedStyle(c).backgroundColor, getComputedStyle(c).color]);
    const lum = s => { const [r, g, b] = s.match(/\d+/g).map(Number); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    check(lum(colors[0]) < 60 && lum(colors[1]) > 180, `dark: the card is dark with light text (${colors.join(" / ")})`);
    await shot(page, "kitchen-dark");
  }
  check(errors.length === 0, `${scheme}: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

await browser.close();
console.log(failed ? `${failed} FAILED` : "all ok");
process.exit(failed ? 1 : 0);
