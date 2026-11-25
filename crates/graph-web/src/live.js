// Pages that keep state, clicked in a cell's output (`live.rs`).
//
// A cell's page is shown in a frame. When the page was drawn by the
// runtime that keeps state (`graph_html::App`), its elements with handlers carry their
// address (`data-graph-key`) and the events they take (`data-graph-on`). This listens to
// those events in the frame, reads each as `graph-patch.js` reads it (`GraphPatch.events`),
// posts it to `/api/page_event` with the cell's id (or the output's, `app:Name.field`), and shows the page it answers (and what
// its components keep now, the page's Graph view): the
// notebook morphs it into the frame (`graphPages.shown`, from the page's own script), so
// what did not change stays, and a box the change opens takes the focus.
(function () {
  "use strict";
  // what a person changed is in properties, which morphing (attributes) does not set
  function settle(doc) {
    doc.querySelectorAll("input[type=checkbox], input[type=radio]").forEach(function (el) {
      el.checked = el.hasAttribute("checked");
    });
  }
  function bind(frame) {
    var doc = frame.contentDocument;
    if (!doc || !doc.body || !window.GraphPatch) return;
    settle(doc);
    if (doc.graphLive || !doc.querySelector("[data-graph-on]")) return;
    doc.graphLive = true;
    window.GraphPatch.events(null, {
      root: doc,
      send: function (fields) {
        // (a cell's page, or an output's in the Application tab)
        var cell = frame.closest(".cell, [data-page-id]");
        if (!cell) return Promise.resolve();
        var id = cell.dataset.pageId || cell.dataset.id;
        fields.set("cell", id);
        return fetch("/api/page_event", { method: "POST", credentials: "same-origin", body: fields })
          .then(function (answer) { return answer.json(); })
          .then(function (answer) {
            if (answer.error) { console.warn("page:", answer.error); return; }
            var now = frame.contentDocument;
            var before = now ? window.GraphPatch.autofocused(now) : [];
            if (window.graphPages) window.graphPages.shown(id, answer.html, answer.state);
            now = frame.contentDocument;
            if (now) { settle(now); window.GraphPatch.focusNew(now, before); }
          });
      },
    });
    submits(doc);
  }
  // The frame may not send forms (its sandbox has no `allow-forms`), so the browser never
  // fires `submit`: Enter in a form's box, or a click on its submit button, fires it here,
  // for the listener above to read.
  function submits(doc) {
    var send = function (form, event) {
      if (!form || !form.matches("[data-graph-on~=submit]")) return;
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
  window.graphLive = { bind: bind };
})();
