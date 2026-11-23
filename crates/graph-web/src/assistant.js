// The Assistant panel: a chat with a model (the local one, or Codex on the server's ChatGPT
// subscription, picked with the provider, model and thinking level above the chat) about the
// notebook's cells. Its answers
// stream in (thinking and tool steps folded away). A change it makes is made at once, as
// an edit of your own would be (so the notebook runs again): there is no approval. Each
// shows in the conversation folded to one line ("edited cell 3 (+4 −1)"); opened, it is
// the diff, with "undo this change".
//
// Loaded as a plain script before the page's module: it adds the panel's template
// (`t-assistant`) and `window.graphAssistant`, whose `attach(bridge)` the module calls with
// what the notebook lets it do: cells(), edit(id, code), insert(afterId, code, first) ->
// new id, remove(id), highlight(src).
(() => {
"use strict";
const tpl = document.createElement("template");
tpl.id = "t-assistant";
tpl.innerHTML = `<div class="pane asst" data-id="assistant"><header><span class="asst-dot" id="asstdot"></span><span class="note" id="asststate" title="">looking for the model…</span><button id="asstclear" title="forget this conversation">clear</button></header>
<div class="asst-pick" id="asstpick"><select id="asstprov" aria-label="the assistant's provider" title="who answers"></select><select id="asstmodel" aria-label="model" title="model"></select><select id="asstfx" aria-label="thinking level" title="thinking level"></select></div>
<div class="body" id="asstlog" aria-live="polite"></div>
<form id="asstform" autocomplete="off"><textarea id="asstin" rows="2" placeholder="ask for a change, e.g. add a field doubling x" aria-label="ask the assistant"></textarea><div class="asst-btns"><button id="asstsend" type="submit">send</button><button id="asststop" type="button" hidden>stop</button></div></form></div>`;
(document.body || document.documentElement).appendChild(tpl);

const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&":"&amp;", "<":"&lt;", ">":"&gt;", '"':"&quot;" })[c]);
// (in the page, or in the Assistant's pane while the docking holds it apart from the page)
const $ = id => document.getElementById(id) || window.graphPaneEl?.assistant?.querySelector?.(`#${CSS.escape(id)}`) || null;
const store = {
  get(k, d) { try { const v = localStorage.getItem(k); return v ? JSON.parse(v) : d; } catch (e) { return d; } },
  set(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); return true; } catch (e) { return false; } },
  del(k) { try { localStorage.removeItem(k); } catch (e) {} },
};

let nb = null;                  // the notebook's bridge
let tag = null;                 // the session's tag (the conversation is kept under it)
let state = { conversation: [], log: [] };
let running = null;             // the turn being read: { turn, ctrl, wake, last, … }
let lastStatus = null;
// the picker: what the server offers (/api/assistant/options), and what this browser picked
let offered = null;
let pick = store.get("graph.assistant.pick", {}) || {};

const key = () => "graph.assistant.v1." + (tag || "none");
function save() {
  // keep it small: the last 60 entries, and the conversation the server reads
  state.log = state.log.slice(-60);
  state.conversation = state.conversation.slice(-40);
  if (!store.set(key(), state)) { state.log = state.log.slice(-10); store.set(key(), state); }
}
function load() {
  const s = store.get(key(), null);
  state = s && Array.isArray(s.log) && Array.isArray(s.conversation) ? s : { conversation: [], log: [] };
}

// ---- rendering
function cellLabel(id) {
  const cs = nb ? nb.cells() : [];
  const k = cs.findIndex(c => c.id === id);
  return k >= 0 ? "cell " + (k + 1) : /^new\d+$/.test(id || "") ? "the new cell" : "a cell no longer there";
}
function hl(src) { try { return nb && nb.highlight ? nb.highlight(src) : esc(src); } catch (e) { return esc(src); } }
function richText(t) {
  // ```code``` blocks highlighted as the language, `code` inline; the rest plain
  const parts = String(t).split(/```[a-zA-Z]*\n?/);
  return parts.map((p, k) => k % 2 ? `<pre class="mono">${hl(p.replace(/\n$/, ""))}</pre>` : esc(p).replace(/`([^`\n]+)`/g, "<code>$1</code>")).join("");
}
function lines(s) { return s === "" ? [] : String(s).replace(/\n$/, "").split("\n"); }
function diff(a, b) {
  const x = lines(a), y = lines(b);
  if (x.length * y.length > 250000) return [...x.map(l => ["del", l]), ...y.map(l => ["add", l])];
  const n = x.length, m = y.length, L = Array.from({ length: n + 1 }, () => new Int32Array(m + 1));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) L[i][j] = x[i] === y[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
  const out = []; let i = 0, j = 0;
  while (i < n && j < m) {
    if (x[i] === y[j]) { out.push(["same", x[i]]); i++; j++; }
    else if (L[i + 1][j] >= L[i][j + 1]) out.push(["del", x[i++]]);
    else out.push(["add", y[j++]]);
  }
  while (i < n) out.push(["del", x[i++]]);
  while (j < m) out.push(["add", y[j++]]);
  return out;
}
function diffHtml(a, b) { return diff(a, b).map(([k, l]) => `<div class="${k}">${hl(l) || " "}</div>`).join(""); }

function empty() {
  return `<div class="asst-empty"><p>Ask for a change to the notebook, e.g. <i>add a field doubling x</i>, or a question about the language.</p>
  <p>The assistant reads the cells and the book, tries its change in a sandbox, and makes it in the notebook at once. Each change is listed here, folded; open one to see what changed, or to undo it. It cannot touch files or run commands.</p></div>`;
}
function renderAll() {
  const log = $("asstlog"); if (!log) return;
  log.innerHTML = state.log.length ? "" : empty();
  for (const e of state.log) log.appendChild(e.t === "user" ? userEl(e) : turnEl(e));
  log.scrollTop = log.scrollHeight;
}
function userEl(e) { const d = document.createElement("div"); d.className = "asst-user"; d.textContent = e.text; return d; }
function turnEl(t) {
  const d = document.createElement("div"); d.className = "asst-turn";
  if (t.thinking) {
    const th = document.createElement("details"); th.className = "asst-think";
    th.innerHTML = `<summary>thinking (${t.thinking.length} characters)</summary><pre></pre>`;
    th.querySelector("pre").textContent = t.thinking; d.appendChild(th);
  }
  for (const s of t.steps || []) d.appendChild(stepEl(s));
  if (t.text) { const x = document.createElement("div"); x.className = "asst-text"; x.innerHTML = richText(t.text); d.appendChild(x); }
  for (const p of t.proposals || []) d.appendChild(propEl(t, p));
  if (t.error) { const x = document.createElement("div"); x.className = "asst-err"; x.textContent = t.error; d.appendChild(x); }
  if (t.live) { const x = document.createElement("div"); x.className = "asst-live"; x.textContent = t.live; d.appendChild(x); }
  else if (t.by && t.finished) { const x = document.createElement("div"); x.className = "asst-by"; x.textContent = t.by; d.appendChild(x); }
  return d;
}
function argsText(a) { if (!a || typeof a !== "object") return ""; const s = JSON.stringify(a); return s === "{}" ? "" : s; }
function stepEl(s) {
  const d = document.createElement("details"); d.className = "asst-step" + (s.ok === false ? " bad" : "");
  const a = argsText(s.args);
  d.innerHTML = `<summary></summary><pre class="mono"></pre>`;
  d.querySelector("summary").textContent = `${s.ok === undefined ? "…" : s.ok ? "✓" : "✗"} ${s.name}${a ? " " + a.slice(0, 80) : ""}`;
  d.querySelector("pre").textContent = (a ? "arguments: " + JSON.stringify(s.args, null, 1) + "\n\n" : "") + (s.text || "(running)");
  return d;
}
// A change, folded to one line: what was done to which cell and how many lines came and
// went. Opened: why, whether the notebook runs with it, the diff, and its undo.
function propEl(t, p) {
  const d = document.createElement("details"); d.className = "asst-prop " + (p.state || "made");
  const before = p.kind === "new" ? "" : p.before ?? p.old_text ?? "", after = p.kind === "delete" ? "" : p.text || "";
  const ds = diff(before, after), plus = ds.filter(x => x[0] === "add").length, minus = ds.filter(x => x[0] === "del").length;
  const where = p.label || (p.kind === "new" ? "a cell" : cellLabel(p.cell_id));
  const count = [plus ? "+" + plus : "", minus ? "−" + minus : ""].filter(x => x).join(" ");
  let line = (p.kind === "edit" ? "edited " : p.kind === "new" ? "added " : "deleted ") + where + (count ? ` (${count})` : "");
  if (p.state === "undone") line += " · undone";
  else if (p.state === "withdrawn") line += " · taken out again by the assistant";
  else if (p.state === "failed") line += " · could not be made: " + (p.failed || "");
  const chk = p.check || {};
  const errs = (chk.errors || []).map(e => (e.cell ? cellLabel(e.cell) + ": " : "") + e.error).join("\n");
  if (p.state === "made" && chk.ok === false) line += " · gives errors";
  d.innerHTML = `<summary></summary><div class="why"></div><div class="chk ${chk.ok ? "good" : "bad"}"></div><pre class="asst-diff mono">${ds.map(([k, l]) => `<div class="${k}">${hl(l) || " "}</div>`).join("")}</pre><div class="btns"></div>`;
  d.querySelector("summary").textContent = line;
  d.querySelector(".why").textContent = p.why || "";
  d.querySelector(".chk").textContent = chk.ok ? "✓ the notebook runs with this, with no new errors" : "✗ with this, the notebook gives errors:\n" + (errs || "it could not be checked");
  if (p.state === "made") {
    const u = document.createElement("button"); u.className = "undo"; u.textContent = "undo this change";
    u.title = p.kind === "edit" ? "put the cell back as it was before this change" : p.kind === "new" ? "take the cell out again" : "put the cell back";
    u.onclick = () => { undo(t, p); renderAll(); save(); };
    d.querySelector(".btns").appendChild(u);
  }
  return d;
}
function mapId(t, id) { return (t.newIds && t.newIds[id]) || id; }
// Makes a change in the notebook, as an edit of the person's own would be made. What is
// needed to show it and to undo it is kept with the turn by the change's id (`made`), so
// a change read again (the stream opened again, the page loaded again) is not made twice.
function make(t, p) {
  if (!nb) { p.state = "failed"; p.failed = "the notebook is not here"; return; }
  t.made = t.made || {}; t.newIds = t.newIds || {};
  const sig = JSON.stringify([p.kind, p.cell_id, p.after_id, p.text]), m = t.made[p.pid];
  if (m && m.sig === sig) { Object.assign(p, m.keep); return; }
  const cs = nb.cells(), keep = {};
  let done = false;
  if (p.kind === "edit") {
    const c = cs.find(c => c.id === p.cell_id);
    // changed again in the same answer: what it was before the first change
    keep.before = m ? m.keep.before : c ? c.code : p.old_text ?? "";
    keep.label = cellLabel(p.cell_id);
    done = nb.edit(p.cell_id, p.text);
  } else if (p.kind === "delete") {
    const k = cs.findIndex(c => c.id === p.cell_id);
    keep.before = m ? m.keep.before : k >= 0 ? cs[k].code : p.old_text ?? "";
    keep.label = cellLabel(p.cell_id);
    keep.prev = k > 0 ? cs[k - 1].id : ""; keep.first = k === 0;
    done = nb.remove(p.cell_id);
  } else {
    const had = t.newIds[p.cell_id];
    if (had && cs.some(c => c.id === had)) done = nb.edit(had, p.text);   // the new cell, written again
    else {
      const after = p.after_id ? mapId(t, p.after_id) : "", at = cs.findIndex(c => c.id === after);
      // a turn first read by this browser after another made its changes (the session's
      // notebook is one): the cell is there already
      const there = at >= 0 ? cs[at + 1] : cs[cs.length - 1];
      const id = !m && there && there.code === p.text && t.adopt ? there.id : nb.insert(at >= 0 ? after : "", p.text);
      if (id) { t.newIds[p.cell_id] = id; done = true; }
    }
    keep.label = "a cell " + (p.after_id ? "after " + cellLabel(mapId(t, p.after_id)) : "at the end");
  }
  keep.state = done ? "made" : "failed";
  if (!done) keep.failed = "the cell is no longer in the notebook";
  Object.assign(p, keep);
  t.made[p.pid] = { sig, keep };
}
// Takes one change back: the cell as it was before it, a new cell out again, a deleted
// one back where it was.
function undo(t, p, state) {
  if (!nb) return;
  let done = false;
  if (p.kind === "edit") done = nb.edit(p.cell_id, p.before ?? p.old_text ?? "");
  else if (p.kind === "new") done = nb.remove(mapId(t, p.cell_id));
  else done = !!nb.insert(p.prev && nb.cells().some(c => c.id === p.prev) ? p.prev : "", p.before ?? "", !!p.first);
  p.state = done ? state || "undone" : "failed";
  if (!done) p.failed = "the cell is no longer in the notebook";
  const m = t.made && t.made[p.pid];
  if (m) Object.assign(m.keep, { state: p.state, failed: p.failed });
}

// ---- the picker: provider, model, thinking level (remembered by this browser)
function provider() {
  const ps = offered ? offered.providers : [];
  return ps.find(p => p.id === pick.provider) || ps.find(p => offered && p.id === offered.default) || ps[0] || null;
}
function model(p) {
  if (!p) return null;
  const want = (pick.model || {})[p.id];
  return p.models.find(m => m.id === want) || p.models.find(m => m.id === p.default_model) || p.models[0] || null;
}
function effort(p, m) {
  if (!m) return "";
  const want = (pick.effort || {})[p.id + "/" + m.id] || (pick.effort || {})[p.id];
  return m.efforts.includes(want) ? want : m.default_effort || m.efforts[0] || "";
}
function choice() {
  const p = provider(), m = model(p);
  return p ? { provider: p.id, model: m ? m.id : "", effort: effort(p, m) } : {};
}
function fillPicker() {
  const pv = $("asstprov"), mo = $("asstmodel"), fx = $("asstfx"); if (!pv || !offered) return;
  const p = provider(), m = model(p), e = effort(p, m);
  const opt = (v, label, sel, title) => `<option value="${esc(v)}"${sel ? " selected" : ""}${title ? ` title="${esc(title)}"` : ""}>${esc(label)}</option>`;
  pv.innerHTML = offered.providers.map(x => opt(x.id, x.label, p && x.id === p.id)).join("");
  pv.hidden = offered.providers.length < 2;
  mo.innerHTML = p ? p.models.map(x => opt(x.id, x.label, m && x.id === m.id, x.about)).join("") : "";
  mo.hidden = !p || p.models.length < 2;
  fx.innerHTML = m ? m.efforts.map(x => opt(x, "thinking: " + x, x === e)).join("") : "";
  fx.hidden = !m || !m.efforts.length;
  pv.disabled = mo.disabled = fx.disabled = !!running;
}
async function options() {
  try { offered = await (await fetch("/api/assistant/options", { credentials: "same-origin" })).json(); } catch (e) {}
  fillPicker();
}
function picked() {
  const p = offered && offered.providers.find(x => x.id === $("asstprov").value);
  if (!p) return;
  const changed = pick.provider !== p.id;
  pick.provider = p.id;
  if (!changed) {
    const before = model(p);
    pick.model = { ...(pick.model || {}), [p.id]: $("asstmodel").value };
    const m = model(p);
    if (m && m === before && $("asstfx").value) pick.effort = { ...(pick.effort || {}), [p.id + "/" + m.id]: $("asstfx").value };
  }
  store.set("graph.assistant.pick", pick);
  fillPicker();
  if (changed) status();
}

// ---- status
function showStatus(st, text) {
  const dot = $("asstdot"), s = $("asststate"); if (!dot) return;
  dot.className = "asst-dot " + (st || "");
  s.textContent = text || st || ""; s.title = text || "";
}
async function status() {
  try {
    const c = choice();
    const r = await (await fetch("/api/assistant/status" + (c.provider ? "?provider=" + encodeURIComponent(c.provider) : ""), { credentials: "same-origin" })).json();
    lastStatus = r;
    // the session's tag changes when the notebook first gets its session: a conversation
    // begun before then is carried over to it
    if (r.session && r.session !== tag && !running) {
      const had = state, oldKey = key(); tag = r.session; load();
      if (!state.log.length && had.log.length) { state = had; save(); store.del(oldKey); }
      renderAll();
      resume();
    }
    // a turn left unread (the server was not reachable when the page loaded)
    if (!running && state.log.some(e => e.t === "turn" && e.id && !e.finished)) resume();
    if (!running) {
      const busy = r.busy && r.state === "ready" ? `busy with another request${r.queue ? ` (${r.queue} waiting)` : ""}` : null;
      showStatus(busy ? "busy" : r.state, busy || r.text);
    }
  } catch (e) { if (!running) showStatus("offline", "the REPL server does not answer"); }
}

// ---- a turn
// The server runs a turn on its own (POST /api/assistant/chat gives its number) and keeps
// its events, numbered. This page reads them as a stream (GET /api/assistant/events), and
// when the stream breaks (a phone asleep, the network gone) it opens it again after the
// last number it has, so nothing is missed and nothing comes twice. Only Stop ends a turn.
function parseEvents(buf, on) {
  let k;
  while ((k = buf.indexOf("\n\n")) >= 0) {
    const block = buf.slice(0, k); buf = buf.slice(k + 2);
    let ev = "message", data = "", id = 0;
    for (const l of block.split("\n")) {
      if (l.startsWith("event:")) ev = l.slice(6).trim();
      else if (l.startsWith("data:")) data += l.slice(5).trim();
      else if (l.startsWith("id:")) id = +l.slice(3).trim() || 0;
    }
    if (!data) continue;
    let v; try { v = JSON.parse(data); } catch (e) { continue; }
    on(ev, v, id);
  }
  return buf;
}
// one event of a turn, applied to it
function apply(turn, ev, d) {
  if (ev === "status") { turn.live = d.text || d.state; showStatus(d.state, d.text); }
  else if (ev === "thinking") turn.thinking += d.text;
  else if (ev === "text") turn.text += d.text;
  else if (ev === "tool_call") { turn.steps.push({ id: d.id, name: d.name, args: d.args }); turn.text = ""; }
  else if (ev === "tool_result") { const s = turn.steps.find(x => x.id === d.id && x.ok === undefined) || turn.steps[turn.steps.length - 1]; if (s) { s.ok = d.ok; s.text = d.text; } }
  else if (ev === "proposal") {
    const old = turn.proposals.findIndex(p => p.pid === d.pid);
    const p = { ...d };
    if (old >= 0) turn.proposals[old] = p; else turn.proposals.push(p);
    make(turn, p);   // at once: there is no approval
  }
  else if (ev === "proposal_withdrawn") {
    // the assistant took a cell it added out again
    const p = turn.proposals.find(p => p.pid === d.pid), m = turn.made && turn.made[d.pid];
    if (p && p.state === "made") undo(turn, p, "withdrawn");
    else if (p && m) Object.assign(p, m.keep);
  }
  else if (ev === "error") { if (!(turn.error || "").split("\n").includes(d.message)) turn.error = (turn.error ? turn.error + "\n" : "") + d.message; }
  else if (ev === "done") { if (d.text) turn.text = d.text; turn.history = d.history || ""; if (d.thread) turn.thread = d.thread; turn.finished = true; }
}
function blank(turn) { Object.assign(turn, { thinking: "", text: "", steps: [], proposals: [], error: "", history: "", seq: 0, finished: false }); }
function know(id) { state.turns = [...(state.turns || []).filter(x => x !== id), id].slice(-30); }
const NOT_KEPT = "this answer is no longer kept on the server (it restarted, or the answer ended more than half an hour ago)";

function busyButtons(on) { const a = $("asstsend"), b = $("asststop"); if (a) a.hidden = on; if (b) b.hidden = !on; for (const id of ["asstprov", "asstmodel", "asstfx"]) { const x = $(id); if (x) x.disabled = on; } }
function paintSoon() { // repaint the live turn at most a few times a second
  if (!running || running.repaint) return;
  running.repaint = setTimeout(() => {
    if (!running) return;
    running.repaint = null;
    const turn = running.turn, log = $("asstlog"), k = state.log.indexOf(turn);
    if (!log || k < 0) return;
    const near = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
    const fresh = turnEl(turn), el = log.children[k];
    if (el) { // keep open what the person opened
      const open = [...el.querySelectorAll("details")].map(d => d.open);
      fresh.querySelectorAll("details").forEach((d, i) => { if (open[i]) d.open = true; });
      el.replaceWith(fresh);
    } else log.appendChild(fresh);
    if (near) log.scrollTop = log.scrollHeight;
  }, 120);
}
// a pause the page cuts short when it wakes or comes back online
function pause(ms) {
  return new Promise(r => {
    const done = () => { clearTimeout(t); if (running && running.wake === done) running.wake = null; r(); };
    const t = setTimeout(done, ms);
    if (running) running.wake = done;
  });
}
// reads the turn's events until `done`, opening the stream again whenever it breaks
async function follow(turn) {
  running = { turn, ctrl: null, wake: null, last: Date.now(), repaint: null, stopping: false };
  busyButtons(true); renderAll();
  let delay = 0;
  while (!turn.finished) {
    if (delay) await pause(delay);
    if (turn.finished) break;
    const ctrl = new AbortController();
    running.ctrl = ctrl; running.last = Date.now();
    let got = false;
    try {
      const res = await fetch(`/api/assistant/events?turn=${turn.id}&after=${turn.seq || 0}`, { credentials: "same-origin", cache: "no-store", signal: ctrl.signal });
      if (res.status === 404) { const j = await res.json().catch(() => ({})); turn.error = j.error || NOT_KEPT; turn.finished = true; break; }
      if (!res.ok || !res.body) throw new Error("the server answered " + res.status);
      if (running.quiet) { running.quiet = false; turn.live = running.before || ""; showStatus("thinking", turn.live || "reconnected"); paintSoon(); }
      const reader = res.body.getReader(), dec = new TextDecoder();
      let buf = "";
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        running.last = Date.now();
        buf = parseEvents(buf + dec.decode(value, { stream: true }), (ev, d, id) => {
          if (id && id <= (turn.seq || 0)) return; // had it already
          if (id) turn.seq = id;
          apply(turn, ev, d); got = true;
        });
        if (got) paintSoon();
        if (turn.finished) { ctrl.abort(); break; } // `done` is the last event
      }
    } catch (e) { /* the stream broke: opened again below */ }
    if (turn.finished) break;
    // quietly: the turn goes on on the server
    delay = got ? 250 : Math.min(15000, Math.max(1000, delay * 2));
    if (!running.quiet) running.before = turn.live;
    running.quiet = true;
    turn.live = navigator.onLine === false ? "offline: waiting for the network (the answer goes on on the server)" : "reconnecting…";
    showStatus("reconnecting", turn.live);
    paintSoon(); save();
  }
  turn.live = "";
  if (turn.history && state.log.includes(turn)) state.conversation.push({ role: "user", content: turn.message || "" }, { role: "assistant", content: turn.history });
  // Codex keeps the conversation as a thread: the next message continues it
  if (turn.thread && state.log.includes(turn)) state.thread = turn.thread;
  if (running) clearTimeout(running.repaint);
  running = null;
  busyButtons(false);
  renderAll(); save(); status();
}
// after waking (the screen back on, the tab shown, the network back): read again now
function wake() {
  if (!running || !running.turn.id) return;
  if (running.wake) running.wake();
  else if (running.ctrl && Date.now() - running.last > 4000) running.ctrl.abort();
}
// a stream that has said nothing (not even its ping every 3 s) for a while is dead
function watchdog() { if (running && running.ctrl && Date.now() - running.last > 12000) running.ctrl.abort(); }

async function send(message) {
  if (running || !nb) return;
  message = message.trim(); if (!message) return;
  const cells = nb.cells().map(c => ({ id: c.id, code: c.code }));
  const user = { t: "user", text: message };
  const opts = choice();
  const turn = { t: "turn", message, thinking: "", text: "", steps: [], proposals: [], error: "", live: "sending…", seq: 0, by: [opts.provider, opts.model, opts.effort].filter(Boolean).join(" · ") };
  state.log.push(user, turn);
  running = { turn, starting: true };
  busyButtons(true); $("asstin").value = "";
  renderAll(); save();
  let r;
  try {
    const res = await fetch("/api/assistant/chat", {
      method: "POST", credentials: "same-origin",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ conversation: state.conversation, cells, message, options: opts, thread: opts.provider === "codex" ? state.thread || null : null }),
    });
    r = await res.json().catch(() => ({ error: "the server answered " + res.status }));
  } catch (e) {
    // the request may have reached the server even though its answer did not
    r = { error: "could not reach the assistant: " + e.message };
    try {
      const j = await (await fetch("/api/assistant/turn", { credentials: "same-origin" })).json();
      if (j.turn && j.message === message && !(state.turns || []).includes(j.turn)) r = { turn: j.turn };
    } catch (e2) {}
  }
  if (!r.turn) {
    turn.error = r.error || "the assistant did not start"; turn.live = ""; turn.finished = true;
    running = null; busyButtons(false); renderAll(); save(); status();
    return;
  }
  turn.id = r.turn; know(r.turn); save();
  await follow(turn);
}
async function stop() {
  if (!running) return;
  const turn = running.turn;
  running.stopping = true;
  turn.live = "stopping…"; paintSoon();
  let r = null;
  try { r = await (await fetch("/api/assistant/stop", { method: "POST", credentials: "same-origin" })).json(); } catch (e) {}
  // the turn's own `error` and `done` come on the stream; without them soon, it ends here
  const end = () => {
    if (!running || running.turn !== turn || turn.finished) return;
    turn.error = turn.error || "stopped"; turn.finished = true;
    if (running.ctrl) running.ctrl.abort();
    if (running.wake) running.wake();
  };
  if (!r || !r.stopped || !turn.id) end(); else setTimeout(end, 6000);
}
// after a reload: the turn this page was reading goes on being read, and a turn of this
// session the page does not have (its storage lost) is shown
let resuming = false;
async function resume() {
  if (running || resuming || !nb) return;
  resuming = true;
  try {
    const j = await (await fetch("/api/assistant/turn", { credentials: "same-origin" })).json();
    if (running) return;
    const last = state.log[state.log.length - 1];
    for (const e of state.log)
      if (e.t === "turn" && !e.finished && (e.id !== j.turn || e !== last)) { e.finished = true; e.live = ""; e.error = e.error || NOT_KEPT; }
    let t = j.turn ? state.log.find(e => e.t === "turn" && e.id === j.turn) : null;
    if (j.turn && !t && !(state.turns || []).includes(j.turn)) {
      t = { t: "turn", id: j.turn, message: j.message || "", seq: 0, adopt: true };
      blank(t);
      state.log.push({ t: "user", text: j.message || "" }, t);
      know(j.turn);
    }
    save(); renderAll();
    if (t && !t.finished) { blank(t); await follow(t); }
  } catch (e) {
  } finally { resuming = false; }
}

let wired = null;
function ensureWired() {
  const form = $("asstform");
  if (!form || form === wired) return;
  wired = form;
  wire(); renderAll(); fillPicker(); busyButtons(!!running);
  if (lastStatus && !running) status();
}
function wire() {
  $("asstform").onsubmit = e => { e.preventDefault(); send($("asstin").value); };
  $("asstin").onkeydown = e => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); send($("asstin").value); } };
  $("asststop").onclick = stop;
  $("asstclear").onclick = () => { if (running) return; state = { conversation: [], log: [], turns: state.turns || [] }; save(); renderAll(); };
  for (const id of ["asstprov", "asstmodel", "asstfx"]) $(id).onchange = picked;
  // Codex's list of models may come in after the page opened
  $("asstmodel").addEventListener("focus", () => { if (offered && !running && offered.providers.some(p => p.catalog === "config" && p.id === "codex")) options(); });
  // a new notebook (once it is empty) starts a new conversation
  const reset = $("reset");
  if (reset) reset.addEventListener("click", () => setTimeout(() => {
    if (nb.cells().some(c => c.code.trim())) return;
    if (running) stop();
    state = { conversation: [], log: [], turns: state.turns || [] }; save(); renderAll();
  }, 50));
}

window.graphAssistant = {
  // the notebook's cells as the panel reads them (for scripted checks)
  cells() { return nb ? nb.cells() : []; },
  attach(bridge) {
    nb = bridge;
    // the panel is wired when its elements are in the page: the layout keeps a tab that is
    // not shown out of the document, so at first it may not be there
    load(); ensureWired(); options().then(status).then(resume);
    new MutationObserver(ensureWired).observe(document.body, { childList: true, subtree: true });
    setInterval(() => { if (!running && document.visibilityState === "visible" && $("asstlog") && $("asstlog").offsetParent) status(); }, 15000);
    // a phone that sleeps, a tab put away, a network that goes: read again on the way back
    setInterval(watchdog, 2000);
    document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") wake(); });
    for (const e of ["pageshow", "online", "focus"]) window.addEventListener(e, wake);
  },
  // what the page's tests read
  get state() { return state; },
  get choice() { return choice(); },
  send, stop,
  get running() { return !!running; },
};
})();
