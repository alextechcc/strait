// The Assistant panel: a chat with the local model about the notebook's cells. Its answers
// stream in (thinking and tool steps folded away); a change it proposes shows as a diff
// against the cell, with Accept (applied as a user edit would be, so the notebook runs
// again) and Reject. Nothing changes without Accept.
//
// Loaded as a plain script before the page's module: it adds the panel's template
// (`t-assistant`) and `window.graphAssistant`, whose `attach(bridge)` the module calls with
// what the notebook lets it do: cells(), edit(id, code), insert(afterId, code) -> new id,
// remove(id), highlight(src).
(() => {
"use strict";
const tpl = document.createElement("template");
tpl.id = "t-assistant";
tpl.innerHTML = `<div class="pane asst" data-id="assistant"><header><span class="asst-dot" id="asstdot"></span><span class="note" id="asststate" title="">looking for the model…</span><button id="asstall" hidden title="accept every pending proposal">accept all</button><button id="asstclear" title="forget this conversation">clear</button></header>
<div class="body" id="asstlog" aria-live="polite"></div>
<form id="asstform" autocomplete="off"><textarea id="asstin" rows="2" placeholder="ask for a change, e.g. add a field doubling x" aria-label="ask the assistant"></textarea><div class="asst-btns"><button id="asstsend" type="submit">send</button><button id="asststop" type="button" hidden>stop</button></div></form></div>`;
(document.body || document.documentElement).appendChild(tpl);

const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&":"&amp;", "<":"&lt;", ">":"&gt;", '"':"&quot;" })[c]);
const $ = id => document.getElementById(id);
const store = {
  get(k, d) { try { const v = localStorage.getItem(k); return v ? JSON.parse(v) : d; } catch (e) { return d; } },
  set(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); return true; } catch (e) { return false; } },
  del(k) { try { localStorage.removeItem(k); } catch (e) {} },
};

let nb = null;                  // the notebook's bridge
let tag = null;                 // the session's tag (the conversation is kept under it)
let state = { conversation: [], log: [] };
let running = null;             // { ctrl, turn, el }
let lastStatus = null;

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
  <p>The assistant reads the cells and the book, tries its change in a sandbox, and proposes it: nothing changes until you press Accept. It cannot touch files or run commands.</p></div>`;
}
function renderAll() {
  const log = $("asstlog"); if (!log) return;
  log.innerHTML = state.log.length ? "" : empty();
  for (const e of state.log) log.appendChild(e.t === "user" ? userEl(e) : turnEl(e));
  pendingButtons();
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
function propEl(t, p) {
  const d = document.createElement("div"); d.className = "asst-prop " + (p.state || "pending");
  const cur = nb ? nb.cells().find(c => c.id === p.cell_id) : null;
  let title, body, warn = "";
  if (p.kind === "edit") {
    title = "Edit " + cellLabel(p.cell_id);
    // pending: against the cell as it is now; decided: as it was when proposed
    const live = !p.state || p.state === "pending";
    const now = live && cur ? cur.code : p.old_text || "";
    if (!cur && p.state === "pending") warn = "this cell is no longer in the notebook";
    else if (cur && p.old_text != null && cur.code !== p.old_text && p.state === "pending") warn = "the cell has changed since this was proposed: the diff is against it as it is now";
    body = diffHtml(now, p.text);
  } else if (p.kind === "new") {
    title = "New cell " + (p.after_id ? "after " + cellLabel(mapId(t, p.after_id)) : "at the end");
    body = diffHtml("", p.text);
  } else {
    title = "Delete " + cellLabel(p.cell_id);
    if (!cur && p.state === "pending") warn = "this cell is no longer in the notebook";
    body = diffHtml((!p.state || p.state === "pending") && cur ? cur.code : p.old_text || "", "");
  }
  const chk = p.check || {};
  const errs = (chk.errors || []).map(e => (e.cell ? cellLabel(e.cell) + ": " : "") + e.error).join("\n");
  d.innerHTML = `<div class="ttl"></div><div class="why"></div><div class="chk ${chk.ok ? "good" : "bad"}"></div>${warn ? '<div class="warn"></div>' : ""}<pre class="asst-diff mono">${body}</pre><div class="btns"></div>`;
  d.querySelector(".ttl").textContent = title;
  d.querySelector(".why").textContent = p.why || "";
  d.querySelector(".chk").textContent = chk.ok ? "✓ the notebook runs with this, with no new errors" : "✗ with this, the notebook gives errors:\n" + (errs || "it could not be checked");
  if (warn) d.querySelector(".warn").textContent = warn;
  const btns = d.querySelector(".btns");
  if (p.state === "pending" || !p.state) {
    const yes = document.createElement("button"); yes.className = "yes"; yes.textContent = "Accept";
    const no = document.createElement("button"); no.textContent = "Reject";
    yes.onclick = () => { accept(t, p); renderAll(); save(); };
    no.onclick = () => { p.state = "rejected"; renderAll(); save(); };
    if (running && running.turn === t) { yes.disabled = no.disabled = true; yes.title = "wait for the answer to finish"; }
    btns.append(yes, no);
  } else {
    const s = document.createElement("span"); s.className = "done";
    s.textContent = p.state === "accepted" ? "accepted" : p.state === "withdrawn" ? "withdrawn by the assistant" : p.state === "failed" ? "could not be applied: " + (p.failed || "") : "rejected";
    btns.appendChild(s);
  }
  return d;
}
function mapId(t, id) { return (t.newIds && t.newIds[id]) || id; }
function accept(t, p) {
  if (!nb) return;
  t.newIds = t.newIds || {};
  let done = false;
  if (p.kind === "edit") done = nb.edit(p.cell_id, p.text);
  else if (p.kind === "delete") done = nb.remove(p.cell_id);
  else {
    const after = p.after_id ? mapId(t, p.after_id) : "";
    if (after && /^new\d+$/.test(after)) { p.state = "failed"; p.failed = "accept the cell it goes after first"; return; }
    const id = nb.insert(after, p.text);
    if (id) { t.newIds[p.cell_id] = id; done = true; }
  }
  if (done) p.state = "accepted"; else { p.state = "failed"; p.failed = "the cell is no longer in the notebook"; }
}
function pending() { const out = []; for (const e of state.log) if (e.t === "turn") for (const p of e.proposals || []) if (!p.state || p.state === "pending") out.push([e, p]); return out; }
function pendingButtons() { const b = $("asstall"); if (b) b.hidden = !!running || pending().length < 2; }

// ---- status
function showStatus(st, text) {
  const dot = $("asstdot"), s = $("asststate"); if (!dot) return;
  dot.className = "asst-dot " + (st || "");
  s.textContent = text || st || ""; s.title = text || "";
}
async function status() {
  try {
    const r = await (await fetch("/api/assistant/status", { credentials: "same-origin" })).json();
    lastStatus = r;
    // the session's tag changes when the notebook first gets its session: a conversation
    // begun before then is carried over to it
    if (r.session && r.session !== tag && !running) {
      const had = state, oldKey = key(); tag = r.session; load();
      if (!state.log.length && had.log.length) { state = had; save(); store.del(oldKey); }
      renderAll();
    }
    if (!running) {
      const busy = r.busy && r.state === "ready" ? `busy with another request${r.queue ? ` (${r.queue} waiting)` : ""}` : null;
      showStatus(busy ? "busy" : r.state, busy || r.text);
    }
  } catch (e) { if (!running) showStatus("offline", "the REPL server does not answer"); }
}

// ---- a turn
function parseEvents(buf, on) {
  let k;
  while ((k = buf.indexOf("\n\n")) >= 0) {
    const block = buf.slice(0, k); buf = buf.slice(k + 2);
    let ev = "message", data = "";
    for (const l of block.split("\n")) {
      if (l.startsWith("event:")) ev = l.slice(6).trim();
      else if (l.startsWith("data:")) data += l.slice(5).trim();
    }
    if (data) { try { on(ev, JSON.parse(data)); } catch (e) {} }
  }
  return buf;
}
async function send(message) {
  if (running || !nb) return;
  message = message.trim(); if (!message) return;
  const cells = nb.cells().map(c => ({ id: c.id, code: c.code }));
  const user = { t: "user", text: message };
  const turn = { t: "turn", thinking: "", text: "", steps: [], proposals: [], error: "", live: "sending…" };
  state.log.push(user, turn);
  const ctrl = new AbortController();
  running = { ctrl, turn };
  $("asstsend").hidden = true; $("asststop").hidden = false; $("asstin").value = "";
  renderAll();
  let el = $("asstlog").lastElementChild, repaint = null, history = null;
  const paint = () => { // repaint the live turn at most a few times a second
    if (repaint) return;
    repaint = setTimeout(() => {
      repaint = null;
      const log = $("asstlog"), near = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
      const fresh = turnEl(turn); if (el && el.parentNode) { // keep open what the person opened
        const open = [...el.querySelectorAll("details")].map(d => d.open);
        fresh.querySelectorAll("details").forEach((d, k) => { if (open[k]) d.open = true; });
        el.replaceWith(fresh);
      } else log.appendChild(fresh);
      el = fresh; if (near) log.scrollTop = log.scrollHeight;
    }, 120);
  };
  const on = (ev, d) => {
    if (ev === "status") { turn.live = d.text || d.state; showStatus(d.state, d.text); }
    else if (ev === "thinking") turn.thinking += d.text;
    else if (ev === "text") turn.text += d.text;
    else if (ev === "tool_call") { turn.steps.push({ id: d.id, name: d.name, args: d.args }); turn.text = ""; }
    else if (ev === "tool_result") { const s = turn.steps.find(x => x.id === d.id && x.ok === undefined) || turn.steps[turn.steps.length - 1]; if (s) { s.ok = d.ok; s.text = d.text; } }
    else if (ev === "proposal") {
      const old = turn.proposals.findIndex(p => p.pid === d.pid);
      const p = { ...d, state: "pending" };
      if (old >= 0) turn.proposals[old] = p; else turn.proposals.push(p);
    }
    else if (ev === "proposal_withdrawn") { const p = turn.proposals.find(p => p.pid === d.pid); if (p) p.state = "withdrawn"; }
    else if (ev === "error") turn.error = (turn.error ? turn.error + "\n" : "") + d.message;
    else if (ev === "done") { if (d.text) turn.text = d.text; history = d.history || null; }
    paint();
  };
  try {
    const res = await fetch("/api/assistant/chat", {
      method: "POST", credentials: "same-origin", signal: ctrl.signal,
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ conversation: state.conversation, cells, message }),
    });
    if (!res.ok || !res.body) throw new Error("the server answered " + res.status);
    const reader = res.body.getReader(), dec = new TextDecoder();
    let buf = "";
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      buf = parseEvents(buf + dec.decode(value, { stream: true }), on);
    }
    if (history === null && !turn.error) turn.error = "the connection ended before the answer did";
  } catch (e) {
    turn.error = ctrl.signal.aborted ? (turn.error || "stopped") : "could not reach the assistant: " + e.message;
  }
  turn.live = "";
  if (history) state.conversation.push({ role: "user", content: message }, { role: "assistant", content: history });
  running = null;
  clearTimeout(repaint);
  $("asstsend").hidden = false; $("asststop").hidden = true;
  renderAll(); save(); status();
}
async function stop() {
  if (!running) return;
  running.turn.error = "stopped";
  try { await fetch("/api/assistant/stop", { method: "POST", credentials: "same-origin" }); } catch (e) {}
  running && running.ctrl.abort();
}

function wire() {
  $("asstform").onsubmit = e => { e.preventDefault(); send($("asstin").value); };
  $("asstin").onkeydown = e => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); send($("asstin").value); } };
  $("asststop").onclick = stop;
  $("asstclear").onclick = () => { if (running) return; state = { conversation: [], log: [] }; store.del(key()); renderAll(); };
  $("asstall").onclick = () => { for (const [t, p] of pending()) accept(t, p); renderAll(); save(); };
  // a new notebook (once it is empty) starts a new conversation
  const reset = $("reset");
  if (reset) reset.addEventListener("click", () => setTimeout(() => {
    if (nb.cells().some(c => c.code.trim())) return;
    if (running) stop();
    state = { conversation: [], log: [] }; store.del(key()); renderAll();
  }, 50));
}

window.graphAssistant = {
  attach(bridge) {
    nb = bridge;
    wire(); load(); renderAll(); status();
    setInterval(() => { if (!running && document.visibilityState === "visible" && $("asstlog") && $("asstlog").offsetParent) status(); }, 15000);
  },
  // what the page's tests read
  get state() { return state; },
  send, stop,
};
})();
