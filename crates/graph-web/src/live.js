// Pages on events, clicked in a cell's output (`live.rs`).
//
// A cell's page is shown in a frame. When the page runs on events (`html.graph`'s
// `BrowserPage`), its elements with handlers are written with the handler's name alone
// (`<button onclick>`). This listens to those events in the frame, reads each as
// `graph-patch.js` reads it (`GraphPatch.events`: the element's path from the frame's body,
// the event's name, its value), posts it to `/api/page_event` with the cell's id, and carries
// out the commands it answers (`GraphPatch.apply`) on the frame's body: the page changes
// where it changed, a row that leaves fades out, and what was typed stays. The log (the
// page's Graph view) is kept with the cell's result. A timer the program started (a
// `StartTimer` to `clock`) is kept here, and sends a `Tick` back each time it fires.
(function () {
  "use strict";
  var HANDLERS = ["click", "dblclick", "input", "change", "submit", "keydown", "focusout"];
  var LISTENS = HANDLERS.map(function (n) { return "[on" + n + "]"; }).join(",");
  // the timers running, by cell: { "k,i": interval }
  var timers = {};

  // what a person changed is in properties, which the page's attributes do not set
  function settle(doc) {
    doc.querySelectorAll("input[type=checkbox], input[type=radio]").forEach(function (el) {
      el.checked = el.hasAttribute("checked");
    });
  }
  function cellOf(frame) {
    var cell = frame.closest(".cell, [data-page-id]");
    return cell ? (cell.dataset.pageId || cell.dataset.id) : null;
  }
  function post(fields) {
    return fetch("/api/page_event", { method: "POST", credentials: "same-origin", body: fields })
      .then(function (answer) { return answer.json(); });
  }
  // what the page answers: its commands carried out on the frame, the timers it asks for
  function answered(frame, id, answer) {
    if (answer.error) { console.warn("page:", answer.error); return; }
    var doc = frame.contentDocument;
    if (doc && doc.body && answer.changes && answer.changes.length) {
      var before = window.GraphPatch.autofocused(doc);
      try { window.GraphPatch.apply(doc.body, answer.changes); }
      catch (e) {
        // the frame is not the page the program thinks it shows: shown afresh
        console.warn("page:", e);
        if (window.graphPages) window.graphPages.shown(id, answer.html, answer.state);
      }
      settle(doc);
      window.GraphPatch.focusNew(doc, before);
    }
    if (window.graphPages) window.graphPages.kept(id, answer.html, answer.state, answer);
    var t = answer.timers || {};
    (t.stop || []).forEach(function (k) { stopTimer(id, String(k)); });
    (t.start || []).forEach(function (s) { startTimer(frame, id, s.timer, s.every_ms); });
  }
  function startTimer(frame, id, timer, ms) {
    var key = String(timer), all = timers[id] || (timers[id] = {});
    if (all[key]) return;
    all[key] = setInterval(function () {
      // a frame no longer shown stops its timers
      if (!frame.isConnected) { stopTimer(id, key); return; }
      var fields = new URLSearchParams();
      fields.set("cell", id);
      fields.set("tick", JSON.stringify(timer));
      post(fields).then(function (answer) { answered(frame, id, answer); });
    }, Math.max(100, ms || 1000));
  }
  function stopTimer(id, key) {
    var all = timers[id];
    if (all && all[key]) { clearInterval(all[key]); delete all[key]; }
  }
  function bind(frame) {
    var doc = frame.contentDocument;
    if (!doc || !doc.body || !window.GraphPatch) return;
    settle(doc);
    if (doc.graphLive || !doc.querySelector(LISTENS)) return;
    doc.graphLive = true;
    window.GraphPatch.events(null, {
      root: doc,
      base: function () { return frame.contentDocument.body; },
      send: function (fields) {
        // (a cell's page, or an output's in the Application tab)
        var id = cellOf(frame);
        if (!id) return Promise.resolve();
        fields.set("cell", id);
        return post(fields).then(function (answer) { answered(frame, id, answer); });
      },
    });
    submits(doc);
  }
  // The frame may not send forms (its sandbox has no `allow-forms`), so the browser never
  // fires `submit`: Enter in a form's box, or a click on its submit button, fires it here,
  // for the listener above to read.
  function submits(doc) {
    var send = function (form, event) {
      if (!form || !form.hasAttribute("onsubmit")) return;
      event.preventDefault();
      form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    };
    doc.addEventListener("keydown", function (event) {
      if (event.key === "Enter" && !event.isComposing && event.target.matches && event.target.matches("input")) send(event.target.form, event);
    }, true);
    doc.addEventListener("click", function (event) {
      var button = event.target.closest && event.target.closest("button, input[type=submit]");
      if (button && button.type === "submit") send(button.form, event);
    }, true);
  }
  window.graphLive = { bind: bind, answered: answered, timers: timers };
})();
