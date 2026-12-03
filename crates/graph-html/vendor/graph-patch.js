// graph-patch.js: changes a page where it changed.
//
// The page is sent commands (html.graph's `Insertion`, `Removal`, `Move`, `TextChange`,
// `AttributeChange`, and for an element that leaves `FadeOut`, `ClassAddition`,
// `DelayedRemoval`), and `GraphPatch.apply(root, commands)` carries them out, in order.
// `root` is the place the page is shown in. Each command's `at` is a path from there,
// each step naming one node among its neighbours: `{"key":"3"}` the element known by that
// key (written `data-key="3"`, or its `id` when it has no other key), `{"place":0}` the
// node at that place.
//
//   {"command":"Insertion","at":[{"place":0},{"place":2}],"html":"<li data-key=\"3\">…</li>"}
//                                            put in, at that place in the element at the path
//   {"command":"Removal","at":[{"place":0},{"key":"3"}]}
//   {"command":"Move","at":[{"place":0},{"key":"3"}],"place":0}
//                                            the node itself moves (focus, what was typed)
//   {"command":"TextChange","at":[{"place":0},{"place":0}],"text":"2"}
//   {"command":"AttributeChange","at":[{"place":0}],"name":"checked","value":true}
//                                            a text, true (written alone) or false (not there)
//   {"command":"FadeOut","at":[…],"ms":200}  fades out, then is taken out
//   {"command":"ClassAddition","at":[…],"name":"leaving"}
//   {"command":"DelayedRemoval","at":[…],"ms":200}
//
// From the first `FadeOut` or `DelayedRemoval` on, an element has left: it is still seen while
// it goes, but no later command finds it and it holds no place, so a new element with its key
// does not meet it (as Svelte and Vue treat an element on its way out).
//
// When only the new HTML is known (an htmx answer, a notebook cell worked out again),
// `GraphPatch.morph(root, html)` changes `root` into it with idiomorph, which keeps the
// elements whose `id`s are in both.
//
// With htmx on the page, an answer with the header `HX-Trigger: {"graph-patch": {"target":
// "#id", "changes": [...]}}` is carried out by the listener at the end of this file, and so is
// a server-sent event named `graph-patch` on an EventSource opened with `GraphPatch.listen(url)`.
(function () {
  "use strict";

  // A node that counts: an element that has not left, or a text that says something.
  function present(node) {
    if (node.nodeType === 1) return !node.graphLeaving;
    if (node.nodeType === 3) return node.nodeValue !== "";
    return false;
  }

  function nodes(parent) {
    return Array.prototype.filter.call(parent.childNodes, present);
  }

  // The node `step` names among the children of `parent`.
  function child(parent, step) {
    var all = nodes(parent);
    if (step.key != null) {
      var key = String(step.key);
      for (var i = 0; i < all.length; i++) {
        var n = all[i];
        if (n.nodeType !== 1) continue;
        // its key (`data-key`), else its address (`data-at`: an element that hears), else its id
        var own = n.getAttribute("data-key");
        if (own == null) own = n.getAttribute("data-at");
        if (own === key || (own == null && n.id === key)) return n;
      }
      throw new Error("graph-patch: no element known by " + JSON.stringify(key));
    }
    var found = all[step.place];
    if (!found) throw new Error("graph-patch: no node at place " + step.place);
    return found;
  }

  function at(root, path) {
    var node = root;
    for (var i = 0; i < path.length; i++) node = child(node, path[i]);
    return node;
  }

  // The node `html` writes, made as a child of `parent` would be (so that `<tr>` or
  // `<option>` are read as what they are).
  function one(parent, html) {
    var range = document.createRange();
    range.selectNodeContents(parent);
    var made = range.createContextualFragment(html);
    return made.childNodes.length === 1 ? made.firstChild : made;
  }

  // What a person changed since the page was written is in properties, not attributes.
  var LIVE = { value: "value", checked: "checked", selected: "selected" };

  // The element has left: no later command finds it or counts it.
  function leave(node) {
    node.graphLeaving = true;
    node.setAttribute("data-leaving", "");
  }
  function removeLater(node, ms) {
    setTimeout(function () { if (node.parentNode) node.parentNode.removeChild(node); }, ms);
  }

  function apply(root, commands) {
    var before = autofocused(root);
    for (var i = 0; i < commands.length; i++) {
      var c = commands[i];
      switch (c.command) {
        case "Insertion": {
          var parent = at(root, c.at.slice(0, -1));
          var place = c.at[c.at.length - 1].place;
          parent.insertBefore(one(parent, c.html), nodes(parent)[place] || null);
          break;
        }
        case "Removal": {
          var gone = at(root, c.at);
          gone.parentNode.removeChild(gone);
          break;
        }
        case "Move": {
          // the node itself is moved: what was typed into it goes with it, and the focus
          // (which a browser drops from a node it moves) is given back, caret and all
          var moved = at(root, c.at), holder = moved.parentNode;
          var others = nodes(holder).filter(function (n) { return n !== moved; });
          var focused = moved.contains(document.activeElement) ? document.activeElement : null;
          var caret = focused && typeof focused.selectionStart === "number" ? [focused.selectionStart, focused.selectionEnd] : null;
          holder.insertBefore(moved, others[c.place] || null);
          if (focused && document.activeElement !== focused) {
            focused.focus();
            if (caret) try { focused.setSelectionRange(caret[0], caret[1]); } catch (e) {}
          }
          break;
        }
        case "TextChange":
          at(root, c.at).nodeValue = c.text;
          break;
        case "AttributeChange": {
          var el = at(root, c.at);
          if (c.value === false) el.removeAttribute(c.name);
          else el.setAttribute(c.name, c.value === true ? "" : c.value);
          if (c.name === "value") el.value = typeof c.value === "string" ? c.value : "";
          else if (LIVE[c.name]) el[LIVE[c.name]] = c.value !== false;
          break;
        }
        case "ClassAddition":
          at(root, c.at).classList.add(c.name);
          break;
        case "FadeOut": {
          var fading = at(root, c.at);
          leave(fading);
          fading.style.transition = "opacity " + c.ms + "ms";
          fading.getBoundingClientRect();  // the opacity it starts from
          fading.style.opacity = "0";
          removeLater(fading, c.ms);
          break;
        }
        case "DelayedRemoval": {
          var going = at(root, c.at);
          leave(going);
          removeLater(going, c.ms);
          break;
        }
        default:
          throw new Error("graph-patch: no command called " + c.command);
      }
    }
    // htmx reads the attributes of what is new
    if (window.htmx && commands.length) window.htmx.process(root);
    if (commands.length) focusNew(root, before);
  }

  function morph(root, html) {
    if (!window.Idiomorph) {
      root.outerHTML = html;
      return;
    }
    window.Idiomorph.morph(root, html, { morphStyle: "outerHTML" });
  }

  // One message: `{ "target": "#id", "changes": [...] }`, or `{ "target": "#id", "html": "…" }`.
  // The target `""` is the document itself (a page that is the whole `html` element). If a
  // command has nowhere to go (the page is not the one the server thinks it is), the page is
  // loaded again.
  function receive(message) {
    var root = message.target ? document.querySelector(message.target) : document;
    if (!root) return;
    try {
      if (message.changes) apply(root, message.changes);
      else if (message.html != null) morph(root, message.html);
    } catch (error) {
      console.error(error);
      window.location.reload();
    }
  }

  function listen(url) {
    var source = new EventSource(url);
    source.addEventListener("graph-patch", function (event) {
      var messages = JSON.parse(event.data);
      (Array.isArray(messages) ? messages : [messages]).forEach(receive);
    });
    return source;
  }

  document.addEventListener("graph-patch", function (event) {
    var detail = event.detail || {};
    var messages = detail.patches || [detail];
    messages.forEach(receive);
  });

  // The path of `node` from `base` (the place the page is shown in), as a command's `at`
  // names it: each step the element's key (`data-key`, else its address `data-at`, else its
  // `id`) or its place among the nodes that count.
  function pathOf(base, node) {
    var steps = [];
    for (var n = node; n && n !== base; n = n.parentNode) {
      var key = n.getAttribute && (n.getAttribute("data-key") != null ? n.getAttribute("data-key") : n.getAttribute("data-at") != null ? n.getAttribute("data-at") : (n.id || null));
      if (key != null) steps.unshift({ key: key });
      else steps.unshift({ place: nodes(n.parentNode).indexOf(n) });
    }
    return n === base ? steps : null;
  }

  // Events for a page on events (graph_html::run). An element that takes events (an
  // `EventHandler`) is written with its address (`data-at`, or `hears` in a page's own text).
  // An event on an element is reported for the nearest such element around it (itself first),
  // as the browser passes its events up; the host hands it to the nearest value there that
  // takes it. `GraphPatch.events(url)` posts each event to `url` as a form: `at` (that
  // element's path from the place the page is shown in, as JSON), `name` (the event: click,
  // dblclick, input, change, submit, keydown, focusout) and `value`: for input, change and
  // focusout the value of the element it happened on; for submit the value of the form's first
  // input, select or textarea; for keydown the key (`Enter`, `Escape`, `a`); and `time_ms`,
  // when it happened (the event's `timeStamp`, rounded to a millisecond). The host finds the
  // element in the page as it is now and hands in the event. The answer is not read: what
  // changed arrives as commands, over `listen`. A submit is not sent the browser's way, and its
  // form is emptied. Events are sent one at a time, in the order they happened, so a box left
  // before a click is reported before the click.
  //
  // `options.root` is the document or element listened to (a frame's document, say),
  // `options.base` the place the page is shown in there (`root` unless given), and
  // `options.send(fields)` sends one event's fields (a `URLSearchParams`) another way,
  // answering a promise.
  function events(url, options) {
    options = options || {};
    var root = options.root || document;
    var base = options.base || root;
    var post = options.send || function (body) {
      return fetch(url, { method: "POST", body: body }).then(function (answer) {
        if (!answer.ok) answer.text().then(function (why) { console.warn("graph-patch:", why); });
      });
    };
    var queue = Promise.resolve();
    function send(element, name, value, time) {
      var at = pathOf(typeof base === "function" ? base() : base, element);
      if (!at) return queue;
      var body = new URLSearchParams();
      body.set("at", JSON.stringify(at));
      body.set("name", name);
      if (value != null) body.set("value", value);
      if (time != null) body.set("time_ms", String(Math.round(time)));
      queue = queue.then(function () { return post(body); }).catch(function (e) { console.warn("graph-patch:", e); });
      return queue;
    }
    function on(name) {
      root.addEventListener(name, function (event) {
        // the nearest element around that hears events (an `EventHandler`: written with its
        // address, `data-at`, or `hears` in a page's own text; the host gives the event to
        // the nearest one around that takes it)
        var element = event.target.closest && event.target.closest("[data-at], [hears]");
        if (!element || element.graphLeaving) return;
        var value = null;
        if (name === "submit") {
          event.preventDefault();
          var form = event.target;
          var field = form.querySelector && form.querySelector("input, select, textarea");
          value = field ? field.value : "";
          if (form.reset) form.reset();
        } else if (name === "input" || name === "change" || name === "focusout") {
          value = event.target.value != null ? event.target.value : element.value;
        } else if (name === "keydown") {
          value = event.key;
        } else if (name === "click" && element.closest("form")) {
          event.preventDefault();
        }
        send(element, name, value, event.timeStamp);
      }, true);
    }
    ["click", "dblclick", "input", "change", "submit", "keydown", "focusout"].forEach(on);
  }

  // After a change, an element drawn with `autofocus` that was not there before takes the
  // focus (a browser does that only when the page loads), with the caret at the end of its
  // text: the box a double-click opens.
  function focusNew(root, before) {
    var all = root.querySelectorAll("[autofocus]");
    for (var i = 0; i < all.length; i++) {
      if (before.indexOf(all[i]) >= 0) continue;
      all[i].focus();
      if (typeof all[i].setSelectionRange === "function" && typeof all[i].value === "string") {
        try { all[i].setSelectionRange(all[i].value.length, all[i].value.length); } catch (e) {}
      }
      return;
    }
  }
  function autofocused(root) {
    return Array.prototype.slice.call(root.querySelectorAll("[autofocus]"));
  }

  window.GraphPatch = { apply: apply, morph: morph, receive: receive, listen: listen, events: events, pathOf: pathOf,
                        focusNew: focusNew, autofocused: autofocused };
})();
