// Pages on events, clicked in a cell's output (`live.rs`).
//
// A cell's page is shown in a frame. When the page runs on events (`html.graph`'s
// `BrowserPage`), its elements that take events (`EventHandler`s) are written with their
// address (`data-at`, or `hears` in a page's own text). This listens to the browser's events
// in the frame, reads each as `graph-patch.js` reads it (`GraphPatch.events`: the path of the
// nearest element around that takes events, from the frame's body, the event's name, its
// value), posts it to `/api/page_event` with the cell's id, and carries
// out the commands it answers (`GraphPatch.apply`) on the frame's body: the page changes
// where it changed, a row that leaves fades out, and what was typed stays. The log (the
// page's Graph view) is kept with the cell's result. A timer the program started (a
// `StartTimer` to `clock`) is kept here, and sends a `Tick` back each time it fires; an
// `TickRequest` sends one, after its `ms`.
(function () {
  "use strict";
  var HANDLERS = ["click", "dblclick", "input", "change", "submit", "keydown", "focusout"];
  // (an element that hears events, an `EventHandler`, is written with its address, `data-at`,
  // or `hears` in a page's own text; an event passes up to the nearest one around)
  var LISTENS = "[data-at], [hears]";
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
  // what went wrong with an event, said under the frame (never only in the console); an
  // event answered clears it
  function told(frame, why) {
    var box = frame.parentElement, el = box && box.querySelector(".pageproblem");
    if (!el && box && why) {
      el = frame.ownerDocument.createElement("div");
      el.className = "pageproblem bad"; el.setAttribute("role", "alert");
      frame.insertAdjacentElement("afterend", el);
    }
    if (el) { el.textContent = why ? "That event did not reach the program: " + why : ""; el.hidden = !why; }
  }
  function answered(frame, id, answer) {
    if (answer.error) { console.warn("page:", answer.error); told(frame, answer.error); return; }
    told(frame, "");
    // (an event nothing on the page takes, a focus leaving a button, was dropped: no change)
    if (answer.dropped) return;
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
    if (window.graphPages) window.graphPages.kept(id, answer.html, answer.state, answer, frame);
    schedule(frame, id, answer);
  }
  // the timers an answer asks for: stopped, started, and `TickRequest`s. With no frame (a program
  // on events with no page, sent to from the Events pane) a timer's answers are kept as the
  // pane keeps its own.
  function schedule(frame, id, answer) {
    var t = answer.timers || {};
    (t.stop || []).forEach(function (k) { stopTimer(id, String(k)); });
    (t.start || []).forEach(function (s) { startTimer(frame, id, s.timer, s.every_ms); });
    (t.after || []).forEach(function (s) { startAfter(frame, id, s.timer, s.ms); });
  }
  function tickAnswered(frame, id, answer) {
    if (frame) { answered(frame, id, answer); return; }
    if (answer.error) { console.warn("page:", answer.error); return; }
    if (window.graphPages) window.graphPages.kept(id, answer.html, answer.state, answer);
    schedule(null, id, answer);
  }
  function gone(frame) { return frame && !frame.isConnected; }
  // a `TickRequest`: one `Tick`, `ms` from now (a later one from the same sender stops it: `stop`)
  function startAfter(frame, id, timer, ms) {
    var key = String(timer), all = timers[id] || (timers[id] = {});
    if (all[key]) return;
    all[key] = setTimeout(function () {
      delete all[key];
      if (gone(frame)) return;
      var fields = new URLSearchParams();
      fields.set("cell", id);
      fields.set("tick", JSON.stringify(timer));
      post(fields).then(function (answer) { tickAnswered(frame, id, answer); });
    }, Math.max(0, ms || 0));
  }
  function startTimer(frame, id, timer, ms) {
    var key = String(timer), all = timers[id] || (timers[id] = {});
    if (all[key]) return;
    all[key] = setInterval(function () {
      // a frame no longer shown stops its timers
      if (gone(frame)) { stopTimer(id, key); return; }
      var fields = new URLSearchParams();
      fields.set("cell", id);
      fields.set("tick", JSON.stringify(timer));
      post(fields).then(function (answer) { tickAnswered(frame, id, answer); });
    }, Math.max(100, ms || 1000));
  }
  function stopTimer(id, key) {
    var all = timers[id];
    // (clearInterval stops a timeout too: one list of timers)
    if (all && all[key]) { clearInterval(all[key]); delete all[key]; }
  }
  function bind(frame) {
    var doc = frame.contentDocument;
    if (!doc || !doc.body || !window.GraphPatch) return;
    settle(doc);
    // (bound once, also when the page has no handler yet: one drawn later is heard too)
    if (doc.graphLive) return;
    doc.graphLive = true;
    pressed(doc);
    window.GraphPatch.events(null, {
      root: doc,
      base: function () { return frame.contentDocument.body; },
      send: function (fields) {
        // (a cell's page, or an output's in the Application tab)
        var id = cellOf(frame);
        if (!id) { told(frame, "this page is not shown by a cell any more"); return Promise.resolve(); }
        fields.set("cell", id);
        doc.graphWaiting = (doc.graphWaiting || 0) + 1;
        var done = function () {
          if (--doc.graphWaiting > 0) return;
          doc.querySelectorAll("[data-graph-busy]").forEach(function (el) { el.removeAttribute("data-graph-busy"); el.removeAttribute("aria-busy"); });
        };
        return post(fields)
          .then(function (answer) { answered(frame, id, answer); })
          .catch(function (e) { told(frame, "the server could not be reached (" + e.message + ")"); })
          .then(done);
      },
    });
    submits(doc);
  }
  // A control clicked (a form sent) shows at once that its event is on its way, until the
  // program has answered: the event, not only the answer, is seen.
  function pressed(doc) {
    ["click", "submit", "change"].forEach(function (name) {
      doc.addEventListener(name, function (event) {
        var el = event.target.closest && event.target.closest(LISTENS);
        if (!el || el.graphLeaving) return;
        if (name === "submit") el = (event.target.querySelector && event.target.querySelector("button, input[type=submit]")) || el;
        el.setAttribute("data-graph-busy", "");
        el.setAttribute("aria-busy", "true");
        // (an event the page could not place is sent nowhere: it does not stay waiting)
        setTimeout(function () { if (!doc.graphWaiting) { el.removeAttribute("data-graph-busy"); el.removeAttribute("aria-busy"); } }, 15000);
      }, true);
    });
  }
  // The frame may not send forms (its sandbox has no `allow-forms`), so the browser never
  // fires `submit`: Enter in a form's box, or a click on its submit button, fires it here,
  // for the listener above to read.
  function submits(doc) {
    var send = function (form, event) {
      // (a form the page hears: it, or an element around it, takes events)
      if (!form || !form.closest(LISTENS)) return;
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
  window.graphLive = { bind: bind, answered: answered, schedule: schedule, timers: timers };
})();
