// The runner cell and its Inputs pane, in a browser (headless Chromium, playwright-core).
// The server builds and runs Rust for this (in bubblewrap): it needs `bwrap`, a Rust
// toolchain and the registry's crates on the machine. Run a local server, then:
//
//   PLAYWRIGHT=/path/to/node_modules/playwright-core CHROMIUM=/usr/bin/chromium \
//     node crates/graph-web/tests/browser/runner.mjs http://127.0.0.1:8799
//
// It checks that
// - the runner cell is first, always there, with its Rust (highlighted) and no Runtime button;
// - a program whose struct has a Rust form: the generated cell takes its inputs, the pane
//   has an editor for each drawn from run's Rust type only (an `i32` takes any i32, an enum
//   its variants), the run's output is under the cell, and the cells show their runtime
//   state inline;
// - a value the program's set refuses can be given on purpose: the struct's door refuses it,
//   said under the cell (what refused it and why) and beside the input it is about;
// - an input changed runs it again at once, and the output and the inline values follow;
// - a graph cell edited while live is checked and run again, the caret where it was;
// - a text is between double quotes at the top, in an option, in a list of structs, in a map;
// - a value the program does not take says so beside its input, and the others stand;
// - the runner cell written in: the compiler's error is shown on it with its place, and put
//   right it runs; a cell of one's own keeps state between runs; "generated cell" gives the
//   generated one back; a type that holds itself has an editor;
// - nothing throws.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT || "playwright-core");
const base = process.argv[2] || "http://127.0.0.1:8799";
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; };
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "/usr/bin/chromium" });
for (const [label, viewport] of [["desktop", { width: 1300, height: 1000 }], ["phone", { width: 390, height: 844 }]]) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  await page.goto(base + "/"); await page.waitForSelector(".cell textarea");
  await page.click("#reset"); await page.waitForTimeout(800);
  const row = p => page.locator(`#rninputs .row.inp[data-p="${p}"]`);
  const hint = p => page.evaluate(p => document.querySelector(`.hint .hn[data-p="${p}"] .hv`)?.textContent ?? null, p);
  // waits until the cell shows this runtime value for a name (the program is asked again a moment after an input changes)
  const hintIs = async (p, want, ms = 12000) => { const t = Date.now(); let got; while (Date.now() - t < ms) { got = await hint(p); if (typeof want === "function" ? want(got) : got === want) return true; await page.waitForTimeout(150); } return false; };
  const out = async () => ((await page.textContent("#rnout")) || "").replace(/\s+/g, " ").trim();
  const state = async () => (await page.textContent("#rnstate")) || "";
  // waits until the runner's output says what is looked for (a build may take a moment)
  const outHas = async (re, ms = 20000) => { const t = Date.now(); while (Date.now() - t < ms) { if (re.test(await out())) return true; await page.waitForTimeout(150); } return false; };

  check(await page.locator("#runtime").count() === 0, `${label}: there is no Runtime button`);
  check(await page.evaluate(() => document.querySelector("#cellsview #runnerbox").compareDocumentPosition(document.querySelector("#cells")) & Node.DOCUMENT_POSITION_FOLLOWING) > 0, `${label}: the runner cell is before the cells`);

  // ---- a struct with a Rust form: the generated cell takes its inputs
  const ta = page.locator(".cell textarea").first();
  await ta.fill('tag Heat; tag Cool; tag Off;\nMode: Heat | Cool | Off;\ncelsius: Float64;\nmode: Mode;\nlevel: in 1..=5;\nthermo: { celsius, mode, level,\n    fahrenheit: celsius * 1.8 + 32.0,\n    on: match mode { Heat => celsius < 20.0, Cool => celsius > 25.0, Off => false },\n    boost: level * 10 };');
  // (`level` starts at the `i32`'s Default, 0, which is not in `in 1..=5`: the door refuses it)
  check(await outHas(/thermo: ThermoOutputs|refused at the door of thermo for level/, 240000), `${label}: the generated cell is built and run (${await out()}; ${await state()})`);
  check(/generated/.test(await state()) && /export thermo;/.test(await state()), `${label}: it says it is generated, and what was exported for it (${await state()})`);
  check((await page.inputValue("#rnta")).includes("pub fn run(&mut self") && await page.locator("#rnpre span").count() > 5, `${label}: its Rust is there, highlighted`);
  const names = await page.locator("#rninputs .row.inp").evaluateAll(rs => rs.map(r => r.dataset.p).sort());
  check(JSON.stringify(names) === JSON.stringify(["celsius", "level", "mode"]), `${label}: the Inputs pane shows run's parameters (${names})`);
  check(await row("mode").locator("select option").allInnerTexts().then(o => o.join()) === "Heat,Cool,Off", `${label}: tags are a choice of the enum's variants`);
  check(await row("level").locator("select").count() === 0 && await row("level").locator("input.vnum").count() === 1, `${label}: a number is its Rust type's editor, not the program's set (1 to 5)`);
  await row("level").locator("input.vnum").fill("1"); await page.waitForTimeout(200);
  await row("celsius").locator("input.vnum").fill("10"); await page.waitForTimeout(200);
  await row("mode").locator("select").selectOption({ label: "Heat" });
  check(await outHas(/fahrenheit: 50\b.*on: true/), `${label}: an input changed runs it again (${await out()})`);
  await page.waitForTimeout(900);
  check(await hintIs("thermo.fahrenheit", v => (v || "").startsWith("50")), `${label}: and the cells show their runtime state inline (${await hint("thermo.fahrenheit")})`);
  await row("level").locator("input.vnum").fill("3");
  check(await outHas(/boost: 30\b/), `${label}: each change runs it (${await out()})`);
  // a value the set refuses, given on purpose: the door refuses it where it happens
  await row("level").locator("input.vnum").fill("9");
  check(await outHas(/refused at the door of thermo for level: .*level/), `${label}: a value the program's set refuses is given, and the door's refusal is under the cell (${await out()})`);
  check(await row("level").locator(".inbox.doorrefused").count() === 1 && /door refuses it/.test(await row("level").locator(".rnwhy").innerText().catch(() => "")), `${label}: and the input it is about is marked`);
  await row("level").locator("input.vnum").fill("3");
  check(await outHas(/boost: 30\b/) && await row("level").locator(".inbox.doorrefused").count() === 0, `${label}: put right, it runs again and the mark goes (${await out()})`);
  check(!(await ta.evaluate(t => t.readOnly)), `${label}: the cells are written in while it is live`);

  // ---- a graph cell edited: checked and run again, the caret where it was
  await ta.focus();
  const at = (await ta.inputValue()).indexOf("level * 10") + "level * 10".length;
  await ta.evaluate((t, at) => t.setSelectionRange(at, at), at);
  await page.keyboard.type("0", { delay: 30 });
  check(await outHas(/boost: 300\b/), `${label}: a cell edited is run again a moment after typing stops (${await out()})`);
  check(await ta.evaluate(t => document.activeElement === t && t.selectionStart) === at + 1, `${label}: the caret is where it was`);

  // ---- every kind of input, from the example; texts are quoted wherever they are
  await page.selectOption("#examples", "inputs");
  await page.waitForFunction(() => document.querySelectorAll("#rninputs .row.inp").length === 8, null, { timeout: 60000 }).catch(() => {});
  await page.waitForTimeout(2500);
  const quotes = async loc => (await loc.locator(".vwrap.vquoted > .vq").allInnerTexts()).join("");
  check(await page.locator("#rninputs .row.inp").count() === 8, `${label}: the example's eight inputs are run's parameters (${await state()})`);
  check(await quotes(row("code")) === '""', `${label}: a text at the top is between double quotes`);
  check(await row("code").locator(".inwhy").count() === 1, `${label}: a value the program does not take says so beside its input`);
  // (`id` starts at the `i32`'s Default, 0, which `Int32 & > 0` refuses: given 1)
  await row("id").locator("input.vnum").fill("1"); await page.waitForTimeout(800);
  check(await hintIs("id", "1"), `${label}: and the other inputs stand (id is ${await hint("id")})`);
  await row("code").locator("input.vtext").fill("ABC"); await page.waitForTimeout(1500);
  check(await hintIs("code", '"ABC"') && await row("code").locator(".inwhy").count() === 0, `${label}: typed, it is taken (${await hint("code")})`);
  await row("note").locator("select").first().selectOption({ label: "Some" }); await page.waitForTimeout(600);
  check(await quotes(row("note")) === '""', `${label}: a text in an option is between double quotes`);
  await row("note").locator("input.vtext").fill('say "hi"'); await page.waitForTimeout(1500);
  check(await hintIs("note", '"say \\"hi\\""'), `${label}: a quote typed is part of the text (${await hint("note")})`);
  await row("items").locator(".vadd").click(); await page.waitForTimeout(400);
  check(await quotes(row("items")) === '""', `${label}: a text in a list's struct is between double quotes`);
  await row("items").locator("input.vtext").first().fill("pen"); await page.waitForTimeout(300);
  // (a new line's `qty` is the `i32`'s Default, 0, which `Item` refuses: given 1)
  await row("items").locator("input.vnum").first().fill("1"); await page.waitForTimeout(1500);
  check(await hintIs("items", '[{ name: "pen", qty: 1 }]'), `${label}: a list of structs is given (${await hint("items")})`);
  await row("prices").locator(".vadd").click(); await page.waitForTimeout(400);
  check(await quotes(row("prices")) === '""', `${label}: a map's name is between double quotes`);
  await row("shape").locator("select").first().selectOption({ label: "Square" }); await page.waitForTimeout(300);
  await row("shape").locator("input.vnum").first().fill("2.5"); await page.waitForTimeout(1500);
  check(await hintIs("shape", '{ kind: "square", side: 2.5.float }'), `${label}: a choice of structs: the variant, then its fields (${await hint("shape")})`);
  check(await hintIs("label", '"ABC x1"'), `${label}: what follows from the inputs is worked out (${await hint("label")})`);

  // ---- the runner cell written in
  await page.click("#reset"); await page.waitForTimeout(800);
  await page.locator(".cell textarea").first().fill("a: 1;");
  await page.waitForTimeout(1500);
  const cell = bad => `use graph_ui::{runner, Interface};

#[derive(Interface, Default)]
pub enum Tree {
    #[default]
    Leaf,
    Node(Vec<Tree>),
}

#[derive(Interface, Default)]
pub struct App {
    total: i64,
}

#[runner(state)]
impl App {
    pub fn run(&mut self, add: i64, name: &str, tree: Tree) -> String {
        self.total += add${bad ? " + nope" : ""};
        format!("{name}: {}", self.total)
    }
}
`;
  await page.fill("#rnta", cell(true));
  const t0 = Date.now();
  await page.waitForFunction(() => /cannot find value `nope`/.test(document.querySelector("#rnerrors")?.textContent || ""), null, { timeout: 30000 }).catch(() => {});
  const errs = (await page.textContent("#rnerrors")) || "";
  check(/cannot find value `nope`/.test(errs) && /runner cell:18:/.test(errs), `${label}: the compiler's error is shown on the cell, with its place (${errs.slice(0, 80).replace(/\n/g, " ")}; ${Date.now() - t0} ms)`);
  check(await page.locator("#rned .rn-mark").count() >= 1, `${label}: and the place is marked in the text`);
  await page.fill("#rnta", cell(false));
  await page.waitForFunction(() => document.querySelectorAll("#rninputs .row.inp").length === 3 && !document.querySelector("#rnerrors").textContent, null, { timeout: 30000 }).catch(() => {});
  check(/your own/.test(await state()) && /built/.test(await state()) && (await page.locator("#rnerrors").isHidden() || await page.locator("#rnerrors.warnonly").count() === 1), `${label}: put right, it builds (${await state()}; ${((await page.textContent("#rnerrors")) || "").slice(0, 200)})`);
  check(await quotes(row("name")) === '""', `${label}: a Rust &str is a text between double quotes`);
  await row("add").locator("input.vnum").fill("5");
  check(await outHas(/: 5"/), `${label}: it runs (${await out()})`);
  await row("name").locator("input.vtext").fill("sum");
  check(await outHas(/"sum: 10".*total: 10/), `${label}: the struct keeps its state from run to run, and shows it (${await out()})`);
  // a type that holds itself: Node, then a member that is a Tree again
  await row("tree").locator("select").first().selectOption({ label: "Node" }); await page.waitForTimeout(300);
  await row("tree").locator(".vadd").first().click(); await page.waitForTimeout(300);
  check(await row("tree").locator("select").count() === 2, `${label}: a type that holds itself has an editor, as deep as asked`);
  await page.click("#rnreset");
  check(await outHas(/total: (5|0)\b/), `${label}: reset state starts it again (${await out()})`);
  await page.click("#rndefault");
  await page.waitForFunction(() => /generated/.test(document.querySelector("#rnstate")?.textContent || ""), null, { timeout: 30000 }).catch(() => {});
  check(/generated/.test(await state()) && !(await page.inputValue("#rnta")).includes("pub enum Tree"), `${label}: "generated cell" gives the generated one back`);
  check(errors.length === 0, `${label}: nothing throws ${JSON.stringify(errors)}`);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/runner-${label}.png`, fullPage: true });
  await ctx.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : "all passed");
process.exit(failed ? 1 : 0);
