// graph-patch.js: changes a page where it changed.
//
// The server knows what changed between the page it sent and the page as it is now
// (graph_html::patch::diff), and sends that as a list of ops. `GraphPatch.apply(root, ops)`
// does them, in order. A path is the positions to follow from `root` through childNodes.
//
//   {"op":"text","path":[0,1],"text":"Bob"}                the text node at path says this
//   {"op":"set_attr","path":[0],"name":"class","value":"user"}
//   {"op":"remove_attr","path":[0],"name":"disabled"}
//   {"op":"move","path":[1],"from":2,"to":0}               a child changes places (the node is moved, not made again)
//   {"op":"insert","path":[1],"at":0,"html":"<li>…</li>"}   one new child
//   {"op":"remove","path":[1],"at":3}
//   {"op":"replace","path":[1,0],"html":"…"}               the node at path is another one now
//   {"op":"html","path":[1],"html":"…"}                    all that is inside the element
//
// When only the new HTML is known (an htmx answer, a notebook cell worked out again),
// `GraphPatch.morph(root, html)` changes `root` into it with idiomorph, which keeps the
// elements whose `id`s are in both.
//
// With htmx on the page, an answer with the header `HX-Trigger: {"graph-patch": {"target":
// "#id", "ops": [...]}}` is applied by the listener at the end of this file, and so is a
// server-sent event named `graph-patch` on an EventSource opened with `GraphPatch.listen(url)`.
(function () {
  "use strict";

  function at(root, path) {
    var node = root;
    for (var i = 0; i < path.length; i++) {
      node = node.childNodes[path[i]];
      if (!node) throw new Error("graph-patch: no node at " + JSON.stringify(path));
    }
    return node;
  }

  // The one node `html` writes, made as a child of `parent` would be (so that `<tr>` or
  // `<option>` are read as what they are).
  function one(parent, html) {
    var range = document.createRange();
    range.selectNodeContents(parent);
    var made = range.createContextualFragment(html);
    return made.childNodes.length === 1 ? made.firstChild : made;
  }

  // What a person changed since the page was written is in properties, not attributes.
  var LIVE = { value: "value", checked: "checked", selected: "selected" };

  function apply(root, ops) {
    for (var i = 0; i < ops.length; i++) {
      var op = ops[i];
      var node = at(root, op.path);
      switch (op.op) {
        case "text":
          node.nodeValue = op.text;
          break;
        case "set_attr":
          node.setAttribute(op.name, op.value);
          if (LIVE[op.name]) node[LIVE[op.name]] = op.name === "value" ? op.value : true;
          break;
        case "remove_attr":
          node.removeAttribute(op.name);
          if (LIVE[op.name]) node[LIVE[op.name]] = op.name === "value" ? "" : false;
          break;
        case "move": {
          var moved = node.childNodes[op.from];
          node.removeChild(moved);
          node.insertBefore(moved, node.childNodes[op.to] || null);
          break;
        }
        case "insert":
          node.insertBefore(one(node, op.html), node.childNodes[op.at] || null);
          break;
        case "remove":
          node.removeChild(node.childNodes[op.at]);
          break;
        case "replace":
          node.parentNode.replaceChild(one(node.parentNode, op.html), node);
          break;
        case "html":
          node.innerHTML = op.html;
          break;
        default:
          throw new Error("graph-patch: no op called " + op.op);
      }
    }
    // htmx reads the attributes of what is new
    if (window.htmx && ops.length) window.htmx.process(root);
  }

  function morph(root, html) {
    if (!window.Idiomorph) {
      root.outerHTML = html;
      return;
    }
    window.Idiomorph.morph(root, html, { morphStyle: "outerHTML" });
  }

  // One message: `{ "target": "#id", "ops": [...] }`, or `{ "target": "#id", "html": "…" }`.
  // If an op has nowhere to go (the page is not the one the server thinks it is), the page
  // is loaded again.
  function receive(message) {
    var root = document.querySelector(message.target);
    if (!root) return;
    try {
      if (message.ops) apply(root, message.ops);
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

  // Events for a page whose state the server keeps (graph_html::App). An element with
  // handlers is drawn with `data-graph-key` (its address) and `data-graph-on` (the events it
  // has handlers for). `GraphPatch.events(url)` posts each such event to `url` as a form:
  // `target` (the address), `name` (the event: click, input, change, submit) and `value`
  // (for input and change, the element's value; for submit, the value of the form's first
  // input, select or textarea). The answer is not read: what changed arrives as ops, over
  // `listen`. A submit is not sent the browser's way, and its form is emptied.
  function events(url) {
    function send(element, name, value) {
      var body = new URLSearchParams();
      body.set("target", element.getAttribute("data-graph-key"));
      body.set("name", name);
      if (value != null) body.set("value", value);
      return fetch(url, { method: "POST", body: body }).then(function (answer) {
        if (!answer.ok) answer.text().then(function (why) { console.warn("graph-patch:", why); });
      });
    }
    function on(name) {
      document.addEventListener(name, function (event) {
        var element = event.target.closest && event.target.closest("[data-graph-on]");
        while (element && element.getAttribute("data-graph-on").split(" ").indexOf(name) < 0) {
          element = element.parentElement && element.parentElement.closest("[data-graph-on]");
        }
        if (!element) return;
        var value = null;
        if (name === "submit") {
          event.preventDefault();
          var field = element.querySelector("input, select, textarea");
          value = field ? field.value : "";
          element.reset();
        } else if (name === "input" || name === "change") {
          value = element.value;
        } else if (name === "click" && element.closest("form")) {
          event.preventDefault();
        }
        send(element, name, value);
      }, true);
    }
    ["click", "input", "change", "submit"].forEach(on);
  }

  window.GraphPatch = { apply: apply, morph: morph, receive: receive, listen: listen, events: events };
})();
