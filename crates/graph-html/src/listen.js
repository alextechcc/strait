// graph-listen.js: the page script of a page app (`graph_html::serve`).
//
// The program's `LISTEN` (written by the generator: only the elements, kinds and fields the
// program reads) is in `<script type="application/json" id="graph-listen">`, each entry
// `{"at":["todos","rows",null,"box"],"kind":"Change","only":[["key",["Enter"]]],"fields":["target.checked"]}`
// (`null` where a key goes). An element that is a thing is written with its path through ids,
// `data-at="todos.rows.4.box"`. For each kind listed, one listener on the document: an event
// on an element whose path a listen fits, that passes the listen's tests, is sent to the
// server as `{ "at": [...], "type": "Change", "fields": { "target.checked": true } }`, with
// only the fields listed. Other events (another key, an element nobody listens to) never
// leave the browser.
//
// The commands the program answers arrive as server-sent events on `events` and are carried
// out with `graph-patch.js` on `#page`; the first, when the browser connects, is the page as
// it is now.
(function () {
  "use strict";
  var data = document.getElementById("graph-listen");
  var LISTEN = data ? JSON.parse(data.textContent) : [];
  var root = document.getElementById("page");

  // a field read from the event: `key`, `target.value`, `time_ms` (the event's time)
  function read(ev, field) {
    if (field === "time_ms") return Math.round(ev.timeStamp);
    var v = ev;
    field.split(".").forEach(function (f) { v = v == null ? v : v[f]; });
    return v;
  }
  function fits(at, path) {
    if (at.length !== path.length) return false;
    for (var i = 0; i < at.length; i++) {
      if (at[i] === null ? !/^[0-9]+$/.test(path[i]) : at[i] !== path[i]) return false;
    }
    return true;
  }
  function passes(l, ev) {
    return l.only.every(function (t) { return t[1].indexOf(String(read(ev, t[0]))) >= 0; });
  }

  // the browser's name for each of the library's kinds (`html.graph`'s `BrowserEvent`)
  var NAMES = {
    Click: "click", DblClick: "dblclick", InputEvent: "input", Change: "change",
    KeyDown: "keydown", Submit: "submit", FocusOut: "focusout",
  };
  var byKind = {};
  LISTEN.forEach(function (l) { (byKind[l.kind] = byKind[l.kind] || []).push(l); });
  Object.keys(byKind).forEach(function (kind) {
    if (!NAMES[kind]) return;
    document.addEventListener(NAMES[kind], function (ev) {
      var el = ev.target && ev.target.closest ? ev.target.closest("[data-at]") : null;
      if (!el) return;
      var path = el.getAttribute("data-at").split(".");
      var l = byKind[kind].filter(function (l) { return fits(l.at, path) && passes(l, ev); })[0];
      if (!l) return;
      if (kind === "Submit") ev.preventDefault();
      var fields = {};
      l.fields.forEach(function (f) { fields[f] = read(ev, f); });
      var at = path.map(function (p, i) { return l.at[i] === null ? Number(p) : p; });
      fetch("event", { method: "POST", body: JSON.stringify({ at: at, type: kind, fields: fields }) });
    }, true);
  });

  if (window.EventSource && root) {
    var src = new EventSource("events");
    src.onmessage = function (m) { window.GraphPatch.apply(root, JSON.parse(m.data)); };
  }
})();
