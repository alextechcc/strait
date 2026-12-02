// A touch screen (headless Chromium, playwright-core, touch emulated): a tap in the code is a
// text editor's tap, and the hover card opens only by the ⓘ beside the name at the caret, as a
// sheet across the bottom (DESIGN_TYPES §8, "The hover card": a touch screen). Run a local
// server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/touch.mjs http://127.0.0.1:8799 [shots-dir]
//
// It checks, on a phone
// - a scroll and a swipe over names open no card (the editor focused, a name at the caret);
// - a tap on a name places the caret there, keeps the editor focused (the keyboard) and
//   opens no card; what is typed goes in at the tapped place (a tap on a value after ⟶
//   opens none either: tests/browser/hovercard.mjs, on Events 7);
// - the ⓘ beside the name at the caret opens its card, pinned, as a sheet across the bottom;
//   Fields and Flow work in it (Flow scrolls sideways inside it, never the page);
// - a swipe down on the sheet closes it, and so does a tap outside it;
// and on a desktop the card still opens on hover, and a click still places the caret.
// With a second argument, screenshots are written there (`touch-*.png`).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
const shots = process.argv[3] || null;
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });

const ROOM = "/// A room: its width and height, and the area they make.\nRoom: { w: Int32, h: Int32, area: w * h }";
const KITCHEN = "kitchen: Room: { w: 3, h: 4 };\nhall: Room: { w: 2, h: 9 }";

async function open(phone) {
  const ctx = await browser.newContext(phone
    ? { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, deviceScaleFactor: 2 }
    : { viewport: { width: 1300, height: 900 } });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/");
  await page.waitForSelector(".cell .cm-content");
  await page.click("#reset").catch(() => {});
  await page.waitForTimeout(700);
  await page.locator(".cell .cm-content").nth(0).fill(ROOM);
  await page.click("#addcell"); await page.waitForTimeout(250);
  await page.locator(".cell .cm-content").nth(1).fill(KITCHEN);
  await page.waitForTimeout(2500);
  // nothing focused, nothing open, to start with
  await page.evaluate(() => { document.activeElement?.blur?.(); document.getElementById("hovercard")?.setAttribute("hidden", ""); });
  return { ctx, page, errors };
}
// the middle of the `k`th character of the `nth` whole word `word` in the cells' text
async function wordAt(page, word, nth = 0, k = 1) {
  return page.evaluate(([word, nth, k]) => {
    let seen = 0;
    for (const pre of document.querySelectorAll(".cell .ed .cm-content")) {
      const w = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT); let n;
      while ((n = w.nextNode())) {
        if (n.parentElement.closest(".hint")) continue;
        const re = new RegExp(`(^|[^\\w])${word}(?![\\w])`, "g"); let m;
        while ((m = re.exec(n.data))) {
          if (seen++ < nth) continue;
          const i = m.index + m[1].length + k, rg = document.createRange(); rg.setStart(n, i); rg.setEnd(n, i + 1);
          const q = rg.getBoundingClientRect(); return { x: q.left + 1, y: q.top + q.height / 2 };
        }
      }
    }
    return null;
  }, [word, nth, k]);
}
const shown = page => page.evaluate(() => { const c = document.getElementById("hovercard"); return !!c && !c.hidden; });
const info = page => page.evaluate(() => { const b = document.getElementById("capinfo"); if (!b || b.hidden) return null; const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width }; });
const caret = page => page.evaluate(() => {
  const ed = document.activeElement?.closest?.(".cell .cm-editor"); if (!ed) return null;
  return { at: ed.selectionStart, to: ed.selectionEnd, text: ed.value };
});
// a finger moved from `a` to `b` in `n` steps (touch events, as a phone sends them)
async function swipe(cdp, page, a, b, n = 10) {
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: a.x, y: a.y }] });
  for (let k = 1; k <= n; k++) {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: a.x + (b.x - a.x) * k / n, y: a.y + (b.y - a.y) * k / n }] });
    await page.waitForTimeout(16);
  }
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
}
async function shot(page, name) { if (shots) await page.screenshot({ path: `${shots}/touch-${name}.png` }); }

// ---- a phone
{
  const { ctx, page, errors } = await open(true);
  const cdp = await ctx.newCDPSession(page);
  check(await page.evaluate(() => matchMedia("(hover: none)").matches), "phone: the page sees a screen with no hover");

  // a tap on a name: the caret there, the editor focused, no card
  let p = await wordAt(page, "kitchen", 0, 3);
  await page.touchscreen.tap(p.x, p.y); await page.waitForTimeout(1500);
  let c = await caret(page);
  const line = KITCHEN.indexOf("kitchen");
  check(!!c && c.at === c.to && c.at === line + 3, `tap: the caret is where the name was tapped (${JSON.stringify(c && { at: c.at, to: c.to })}, wanted ${line + 3})`);
  check(!(await shown(page)), "tap: no card opens");
  await page.waitForTimeout(1500);
  check(!(await shown(page)) && !!(await caret(page)), "tap: still no card a moment later, and the editor keeps the focus (the keyboard)");
  const i = await info(page);
  check(!!i && i.w >= 24, `tap: an ⓘ is beside the name at the caret (${JSON.stringify(i)})`);
  await shot(page, "phone-tap-info");

  // typing goes in at the tapped place
  await page.keyboard.type("Z"); await page.waitForTimeout(300);
  c = await caret(page);
  check(!!c && c.text.includes("kitZchen: Room") && c.at === line + 4, `typing: the text goes in at the tapped place (${c && JSON.stringify(c.text.split("\n")[0])})`);
  check(!(await shown(page)) && !(await info(page)), "typing: no card, and the ⓘ steps aside while typing");
  await page.keyboard.press("Backspace"); await page.waitForTimeout(2500);

  // a tap on another name moves the caret there; still no card
  p = await wordAt(page, "hall", 0, 1);
  await page.touchscreen.tap(p.x, p.y); await page.waitForTimeout(1500);
  c = await caret(page);
  check(!!c && c.at === KITCHEN.indexOf("hall") + 1 && !(await shown(page)), `tap on hall: the caret moves to it, no card (${c && c.at})`);

  // a swipe and a scroll over names (the editor focused, a name at the caret): no card
  const room = await wordAt(page, "Room", 0, 1), kit = await wordAt(page, "kitchen", 0, 1);
  await swipe(cdp, page, { x: 30, y: kit.y + 40 }, { x: 360, y: room.y - 10 }); await page.waitForTimeout(1500);
  check(!(await shown(page)), "swipe across names: no card");
  await swipe(cdp, page, { x: kit.x, y: kit.y }, { x: kit.x, y: kit.y - 200 }, 12); await page.waitForTimeout(1500);
  check(!(await shown(page)), "swipe up from a name: no card");
  await swipe(cdp, page, { x: room.x, y: room.y }, { x: room.x, y: room.y + 200 }, 12); await page.waitForTimeout(1500);
  check(!(await shown(page)), "swipe down from a name: no card");
  await cdp.send("Input.synthesizeScrollGesture", { x: kit.x, y: kit.y, yDistance: -150, gestureSourceType: "touch", speed: 600 });
  await page.waitForTimeout(800);
  await cdp.send("Input.synthesizeScrollGesture", { x: 200, y: 400, yDistance: 150, gestureSourceType: "touch", speed: 600 });
  await page.waitForTimeout(1500);
  check(!(await shown(page)), "scrolling the page over names: no card");

  // the ⓘ: the card, pinned, a sheet across the bottom
  p = await wordAt(page, "kitchen", 0, 2);
  await page.touchscreen.tap(p.x, p.y); await page.waitForTimeout(1200);
  const b = await info(page);
  check(!!b, "the ⓘ is there again after a tap");
  if (b) await page.touchscreen.tap(b.x, b.y);
  await page.waitForFunction(() => { const c = document.getElementById("hovercard"); return c && !c.hidden && c.querySelector(".hc-row"); }, null, { timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(800);
  const card = page.locator("#hovercard");
  const box = await card.boundingBox().catch(() => null);
  check(await shown(page) && (await card.getAttribute("data-pinned")) === "1" && await card.evaluate(c => c.classList.contains("sheet")) && box && box.width >= 388 && Math.abs(box.y + box.height - 844) < 3,
    `ⓘ: the card opens pinned, as a sheet across the bottom (${JSON.stringify(box)})`);
  const rows = (await card.locator(".hc-row").allInnerTexts()).map(t => t.replace(/\s+/g, " ").trim());
  check(/kitchen/.test(await card.locator(".hc-name").innerText()) && rows.some(r => /^w\b.*3/.test(r)) && rows.some(r => /^area\b.*12/.test(r)), `ⓘ: the card is kitchen's, its fields shown (${rows.join(" | ")})`);
  await shot(page, "phone-sheet-fields");
  // Flow inside the sheet: the steps scroll sideways inside it, never the page
  await card.locator('[data-view="flow"]').tap();
  await page.waitForFunction(() => document.querySelector("#hovercard .hc-graph.laid"), null, { timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(600);
  check(await card.locator(".hc-gn").count() >= 2 && await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "sheet: Flow shows the steps, and the page does not scroll sideways");
  await shot(page, "phone-sheet-flow");
  await card.locator('[data-view="flat"]').tap(); await page.waitForTimeout(500);

  // scrolling the page does not move the sheet
  const before = await card.boundingBox();
  await page.evaluate(() => scrollBy(0, 120)); await page.waitForTimeout(300);
  const after = await card.boundingBox().catch(() => null);
  check(await shown(page) && after && Math.abs(after.y - before.y) < 1, "sheet: a scroll of the page leaves it where it is");

  // a swipe down closes it
  const head = await card.locator(".hc-head").boundingBox();
  await swipe(cdp, page, { x: 195, y: head.y + 4 }, { x: 195, y: head.y + 260 }, 12); await page.waitForTimeout(800);
  check(!(await shown(page)), "sheet: a swipe down closes it");

  // open again; a tap outside closes it, and places the caret as any tap does
  p = await wordAt(page, "hall", 0, 2);
  await page.touchscreen.tap(p.x, p.y); await page.waitForTimeout(1200);
  const b2 = await info(page);
  if (b2) await page.touchscreen.tap(b2.x, b2.y);
  await page.waitForFunction(() => { const c = document.getElementById("hovercard"); return c && !c.hidden && c.querySelector(".hc-row"); }, null, { timeout: 15000 }).catch(() => {});
  check(await shown(page), "ⓘ: hall's card opens");
  // a sideways swipe in the sheet does not close it
  const hb = await card.boundingBox();
  await swipe(cdp, page, { x: 300, y: hb.y + hb.height / 2 }, { x: 60, y: hb.y + hb.height / 2 + 10 }); await page.waitForTimeout(500);
  check(await shown(page), "sheet: a sideways swipe leaves it open");
  p = await wordAt(page, "Room", 0, 1);
  await page.touchscreen.tap(p.x, p.y); await page.waitForTimeout(1500);
  c = await caret(page);
  check(!(await shown(page)) && !!c && c.at === ROOM.indexOf("Room:") + 1, `a tap outside the sheet closes it and places the caret (${c && c.at})`);
  check(errors.length === 0, `phone: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

// ---- a desktop: hover opens the card, a click places the caret, no ⓘ
{
  const { ctx, page, errors } = await open(false);
  let p = await wordAt(page, "kitchen", 0, 2);
  await page.mouse.move(p.x, p.y); await page.mouse.move(p.x + 1, p.y);
  await page.waitForFunction(() => { const c = document.getElementById("hovercard"); return c && !c.hidden && c.querySelector(".hc-row"); }, null, { timeout: 15000 }).catch(() => {});
  check(await shown(page) && !(await page.locator("#hovercard").getAttribute("data-pinned")), "desktop: hovering a name opens its card");
  if (shots) await page.screenshot({ path: `${shots}/touch-desktop-hover.png` });
  await page.mouse.move(600, 860); await page.waitForTimeout(900);
  check(!(await shown(page)), "desktop: the card goes when the pointer leaves");
  p = await wordAt(page, "hall", 0, 2);
  await page.mouse.click(p.x, p.y); await page.waitForTimeout(600);
  const c = await caret(page);
  check(!!c && c.at === KITCHEN.indexOf("hall") + 2 && !(await info(page)), `desktop: a click places the caret, no ⓘ (${c && c.at})`);
  check(errors.length === 0, `desktop: nothing threw (${errors.join("; ")})`);
  await ctx.close();
}

await browser.close();
console.log(failed ? `${failed} FAILED` : "all ok");
process.exit(failed ? 1 : 0);
