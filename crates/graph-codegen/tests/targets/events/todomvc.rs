//! Target: TodoMVC (`crates/graph-web/examples/todomvc.graph`), its list and its page, on the
//! events design of 2026-11-28 (`EventHandler`, topics, things made while running, the browser
//! a `Host`). Hand-written first; the generator writes it (README, rules P1–P8, R1–R6 and
//! T1–T6).
//!
//! - **`In` by path**: the list is `In::Todomvc(TodosEvent)` (the kinds its `events` names,
//!   an `enum` named for its definition), a todo `In::TodomvcAdded(k, TodoEvent)` (the key
//!   first), the topic every todo answers `In::EveryTodo(EveryTodoEvent)`, and a browser that
//!   connects `In::Connected`. A kind with fields is a struct; in an `enum` a kind with none
//!   is a unit variant.
//! - **`Filter: in ["all", "active", "completed"]` is an `enum`** (T1): a set of texts the
//!   program writes, one variant per text; `filter == "all"` is `filter == Filter::All`, and a
//!   `match` on it takes the variants. Nothing writes it as a text, so it has no `as_str`.
//! - **The todos are a `BTreeMap<u64, Todo>`** (R1, R5): each `NewTodo` with words makes one,
//!   keyed by where its event is among the events the list heard (`todomvc_heard`, read
//!   before the event steps it). A todo is what its readers keep of its events: `words` (the
//!   newest saved, trimmed; `added` at first, so `added` is not kept apart), `done` (a
//!   step on the one before, `state.done`) and `editing`. A todo deleted (`Destroy`, or
//!   words saved empty: two flags that never go back) is dropped (R4, R6), so every todo the
//!   map holds is one of `todos`.
//! - **What every todo answers is one walk of the map** (T2): `every_todo`'s `MarkAll` makes
//!   each todo send itself `Mark`, which sets `done`; `ClearCompleted` makes each one that is
//!   done send itself `Destroy`, which drops it: `retain`.
//! - **`left`, `completed` and which todos are shown are worked out where read**, from the
//!   map (`left`, `shown`); `theme` is one `bool` flipped by each `SwitchTheme`.
//! - **The page** (P1–P5): `start` sends it whole (`FIRST_PAGE`), a browser that connects is
//!   sent it as it is now (`page_html`). The theme's two attributes are parts of their own,
//!   sent with no comparison (they flip with each `SwitchTheme`).
//! - **The card's body is one part** (T3), as the page watches it (`html.graph`'s
//!   `inside_parts`: what is inside it is known by keys): what it is worked out from (the todos
//!   and the filter) is kept at the start of an event that can change it (`BodyWas`), and what
//!   it showed is compared with what it shows after the event (`body_changes`), in `Diff`'s
//!   order: at each element,
//!   the nodes whose key is gone are taken out first, then each node wanted, in order, is
//!   changed where it is or put in at its place. A part that is one of two (`match` on the
//!   count, on `completed`, a todo's `editing`) is compared by which it is; the rows shown are
//!   walked by key, both sides in order.
//! - **Each node put in is written by a function or a `const`** (`todo_html`, `EMPTY`, …),
//!   which `page_html` writes the page with too.
//! - **The elements send by their handler fields** (`onclick: Toggle`): the browser's host
//!   routes only elements that are `EventHandler`s, so `LISTEN` is empty and the host hands in
//!   only `Connected`; a Rust host hands in the program's own events (`In`).

use graph_html::patch::{Command, Escaped, Step as At, Value};
use graph_html::{BrowserApp, BrowserEvent, Connected, ElementCommand, Listen, Step};
use std::collections::BTreeMap;

/// The program this is the target of (`crates/graph-web/examples/todomvc.graph`).
pub const PROGRAM: &str = r#"// Generated from `todomvc.notebook` by `cargo graph program`: edit the notebook, not this file.
//! # TodoMVC
//!
//! The classic to-do list of [todomvc.com](https://todomvc.com): type a todo and press
//! Enter, tick it, tick them all, double-click one to change its words (Enter keeps them,
//! Escape forgets them, empty words delete the todo), delete one, see how many are left,
//! show all, the active or the completed ones, and clear the completed ones.
//!
//! The page is a program that runs on events (book, "State: events in, events out"): its
//! elements are data (structs from the HTML library), and an **event** for each thing that
//! can happen. The list is a thing that hears the todos typed, and each todo is a thing of
//! its own that hears its own clicks: each is an `EventHandler`, a value step by step over
//! what it heard. The notebook runs the program and hands it each event the page reports, so the page
//! can be clicked; what comes back is the commands that change the page where it changed. Its
//! look is daisyUI's: a `card`, an `input` joined to buttons, `checkbox`es, `tabs`, a `badge`,
//! and a `toggle` for the light and dark themes.
//!
//! ## The HTML library
//!
//! Elements are structs (`li: { class: "…", body: … }`), daisyUI's components too
//! (`{ ..btn, look: "ghost" }`). It is in a tab of its own.

include "../../graph-html/html.graph";

//! ## The events
//!
//! Each carries the id of its kind (`id`). An event a button holds goes to the nearest thing
//! around it that handles events: a todo's to that todo, the others to the list. An event with a `value: Str`
//! waits for what the element sends: the words typed (a form sent, a box left) or the key
//! pressed. `MarkAll` and `ClearCompleted` go to every todo at once, through the topic
//! `every_todo`; `MarkAll` says whether they are all to be done.

Filter:      in ["all", "active", "completed"];
NewTodo:     { id, value: Str };
ShowOnly:    { id, filter: Filter };
SwitchTheme: { id };

MarkAll:        { id, done: Bool };
ClearCompleted: { id };
every_todo:     [MarkAll | ClearCompleted; _];

Toggle:    { id };
Mark:      { id, done: Bool };
StartEdit: { id };
SaveEdit:  { id, value: Str };
EditKey:   { id, value: Str };
Destroy:   { id };

//! ## A todo
//!
//! A todo is done after an odd number of ticks, or as the newest `Mark` says: an
//! `EventHandler`, each step reading the value one step ago (`state`). When every todo
//! is asked something (`every_todo`), it answers itself (`answer`, which steps over that
//! topic): a `Mark`, or `Destroy` when it is done and the completed ones are cleared. Its words are the newest ones saved, and it is
//! being edited after a double-click until the words are saved or Escape is pressed. Words
//! saved empty delete it, for good, as `Destroy` does. It reads its events by walking them
//! as well as by matching `event`, so it says the kinds it takes once, as the set of its
//! `events`.
//!
//! Double-click the words to edit them: the row is then a form with one box, which keeps the
//! words on Enter (the form is sent) or when it loses the focus, and forgets them on Escape.

Todo: EventHandler: Component: {
    added:  Str,
    events: [Toggle | Mark | StartEdit | SaveEdit | EditKey | Destroy; _],
    done: match event {
        Init      => false,
        _: Toggle => not state.done,
        m: Mark   => m.done,
        _         => state.done,
    },
    answer: EventHandler: {
        events: every_todo,
        send: match event {
            // (in `Mark`'s braces `self` is the `Mark` and `^self` the `answer`: the todo is `^^self`)
            all: MarkAll => Mark: { to: ^^self, done: all.done },
            _: ClearCompleted => match done {
                true  => Destroy: { to: ^^self },
                false => None,
            },
            _ => None,
        },
    },
    words: match [saved.value.trim for saved: SaveEdit in events] {
        [w, ..] => w,
        []      => added,
    },
    editing: match [
        e
        for e: StartEdit | SaveEdit | (EditKey: { value: "Escape" }) in events
    ] { [_: StartEdit, ..] => true, _ => false },
    deleted: events is [.., _: Destroy, ..] or [
        saved for saved: SaveEdit in events
        for keep in match saved.value.trim { "" => [saved], _ => [] },
    ].len > 0,
    view: li: {
        class: match editing {
            true => "list-row tm-row tm-editing",
            false => match done {
                true  => "list-row tm-row tm-done",
                false => "list-row tm-row",
            },
        },
        body: match editing {
            true => [form: {
                key:      "edit",
                class:    "list-col-grow",
                onsubmit: SaveEdit,
                body: input: {
                    key:          "box",
                    class:        "input input-primary tm-edit-box",
                    name:         "title",
                    value:        words,
                    aria_label:   "Edit the todo",
                    autofocus:    true,
                    autocomplete: "off",
                    onkeydown:    EditKey,
                    onfocusout:   SaveEdit,
                },
            }],
            false => [
                {
                    ..checkbox,
                    checked: done,
                    attrs:   { key: "done", aria_label: "Done", onclick: Toggle },
                },
                span: {
                    key:        "title",
                    class:      "list-col-grow tm-title",
                    title:      "Double-click to edit",
                    body:       words,
                    ondblclick: StartEdit,
                },
                {
                    ..btn,
                    look:  "ghost",
                    size:  "sm",
                    class: "btn-square tm-destroy",
                    body:  "✕",
                    attrs: { key: "destroy", aria_label: "Delete", onclick: Destroy },
                },
            ],
        },
    },
};

//! A todo's history by hand, newest first: double-clicked, saved with new words, ticked,
//! marked done with the others, and ticked again. The result is stated, so a wrong step does
//! not build.

check: [
    [t.words, t.done, t.editing]
    for t in [Todo: {
        added: "Walk the dog",
        events: [
            Toggle,
            Mark: { done: true },
            Toggle,
            SaveEdit: { value: "  Walk the cat " },
            StartEdit,
        ],
    }]
];
check: [["Walk the cat", false, false]];

/// One of the filters: a tab, open when it is the one shown.
filter_tab: Component: {
    words:  Str,
    filter: Filter,
    open:   Bool,
    view: button: {
        key:     filter,
        role:    "tab",
        type:    "button",
        class:   match open { true => "tab tab-active", false => "tab" },
        body:    words,
        onclick: ShowOnly: { filter },
    },
};

//! The page's own styles: the layout around daisyUI's components, written with daisyUI's
//! colours (`--color-base-200`, …) so the two themes change them too.

tm_style: [
    "body { margin: 0; }",
    ".tm { background: var(--color-base-200); color: var(--color-base-content); ",
    "  min-height: 100%; padding: 1.5rem 1rem 2rem; font-family: ui-sans-serif, system-ui, sans-serif; }",
    ".tm-head { max-width: 36rem; margin: 0 auto 1rem; display: flex; align-items: center; justify-content: space-between; }",
    ".tm-h1 { font-size: 3rem; font-weight: 200; letter-spacing: .05em; color: var(--color-primary); margin: 0; line-height: 1; }",
    ".tm-theme { display: flex; gap: .4rem; align-items: center; cursor: pointer; opacity: .8; }",
    ".tm-card { max-width: 36rem; margin: 0 auto; }",
    ".tm-card .card-body { gap: .75rem; padding: 1rem; }",
    ".tm-all { font-weight: 700; }",
    ".tm-entry { display: flex; width: 100%; }",
    ".tm-new { min-width: 0; flex: 1; }",
    ".tm-edit-box { width: 100%; }",
    ".tm-row { align-items: center; padding: .5rem .25rem; }",
    ".tm-title { overflow-wrap: anywhere; cursor: text; user-select: none; padding: .25rem 0; }",
    ".tm-done .tm-title { text-decoration: line-through; opacity: .5; }",
    ".tm-destroy { opacity: .35; }",
    ".tm-row:hover .tm-destroy, .tm-destroy:focus { opacity: 1; }",
    ".tm-foot { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; justify-content: space-between; ",
    "  border-top: 1px solid var(--color-base-300); padding-top: .75rem; }",
    ".tm-empty { opacity: .6; text-align: center; padding: .5rem; margin: 0; }",
    ".tm-info { text-align: center; font-size: .8rem; opacity: .6; margin: 1rem 0 0; }",
    "@media (max-width: 30rem) { .tm-foot { justify-content: center; } .tm-h1 { font-size: 2.25rem; } }",
];

//! ## The list
//!
//! The list takes the todos typed, the filters and the theme's switches (the set of its
//! `events`, which it walks): each `NewTodo` with words makes a todo, keyed by where
//! its event is among the events the list heard (`k`, which never changes), in the order they
//! were added; words are trimmed, and empty words add nothing. A deleted todo is left out.
//! Which todos are shown is the newest `ShowOnly`'s; the theme is dark after an odd number of
//! switches. A part of the view that comes and goes has a `key` (`"empty"`, `"foot"`,
//! `"spacer"`): the page then follows what is inside its element as one part, by key (book,
//! "Changing the page in place").

Todos: EventHandler: Component: {
    events: [NewTodo | ShowOnly | SwitchTheme; _],
    added: OrderedMap: { pairs: [
        [k, Todo: { id: id[k], added: n.value.trim }] for [
            k,
            n: NewTodo,
        ] in events.reversed.enumerated
        for keep in match n.value.trim { "" => [], _ => [n] },
    ] },
    todos: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in added.pairs] },
    left: [t for t: { done: false } in todos.values].len,
    completed: todos.values.len - left,
    filter: match [show for show: ShowOnly in events] {
        [show, ..] => show.filter,
        []         => "all",
    },
    theme: match [flip for flip: SwitchTheme in events].len % 2 {
        0 => "light",
        _ => "dark",
    },
    visible: OrderedMap: { pairs: match filter {
        "active"    => [pair for pair: [_, { done: false }] in todos.pairs],
        "completed" => [pair for pair: [_, { done: true }] in todos.pairs],
        _           => todos.pairs,
    } },

    // the box a new todo is typed in, with "toggle all" before it and "Add" after it
    entry: form: {
        key:      "new",
        class:    "join tm-entry",
        onsubmit: NewTodo,
        body: [
            // ("toggle all" is there only when there are todos: all done, unless all are
            // done already)
            ..match todos.values.len {
                0 => [],
                _ => [{
                    ..btn,
                    class: match left {
                        0 => "join-item tm-all btn-success",
                        _ => "join-item tm-all",
                    },
                    body: "✓",
                    attrs: {
                        key:        "toggle-all",
                        type:       "button",
                        title:      "Mark all as complete",
                        aria_label: "Mark all as complete",
                        onclick:    MarkAll: { to: every_todo, done: left > 0 },
                    },
                }],
            },
            input: {
                class:        "input join-item tm-new",
                name:         "title",
                placeholder:  "What needs to be done?",
                aria_label:   "New todo",
                autofocus:    true,
                autocomplete: "off",
            },
            { ..btn, color: "primary", class: "join-item", body: "Add" },
        ],
    },

    rows: ul: { id: "todo-list", class: "list", body: keyed_rows: { rows: visible } },

    counter: {
        ..badge,
        look:  "soft",
        color: "primary",
        attrs: { id: "todo-count" },
        body:  f"{left} {match left { 1 => \"item\", _ => \"items\" }} left",
    },

    filters: div: {
        key:   "filters",
        role:  "tablist",
        class: "tabs tabs-box tabs-sm",
        body: [
            filter_tab: { words: "All", filter: "all", open: ^filter == "all" },
            filter_tab: { words: "Active", filter: "active", open: ^filter == "active" },
            filter_tab: {
                words:  "Completed",
                filter: "completed",
                open:   ^filter == "completed",
            },
        ],
    },

    clear: match completed {
        0 => span: { key: "spacer", class: "tm-spacer", body: "" },
        _ => {
            ..btn,
            look:  "ghost",
            size:  "sm",
            body:  f"Clear completed ({completed})",
            attrs: { key: "clear", onclick: ClearCompleted: { to: every_todo } },
        },
    },

    theme_switch: label: {
        class: "tm-theme",
        body: [
            span: { body: "☀" },
            {
                ..toggle,
                size:    "sm",
                checked: theme == "dark",
                attrs:   { key: "theme", aria_label: "Dark theme", onclick: SwitchTheme },
            },
            span: { body: "☾" },
        ],
    },

    view: div: {
        id:         "todoapp",
        class:      "tm",
        data_theme: theme,
        body: [
            // (finished HTML, not a text: the styles need no escaping, and escaping a long
            // text is slow in the evaluator)
            style: { body: {
                content_type: "text/html",
                html:         (join: { parts: tm_style, by: "\n" }).text,
            } },
            header: {
                class: "tm-head",
                body:  [h1: { class: "tm-h1", body: "todos" }, theme_switch],
            },
            {
                ..card,
                class: "tm-card",
                body: [
                    entry,
                    ..match todos.values.len {
                        0 => [p: {
                            key:   "empty",
                            class: "tm-empty",
                            body:  "Nothing to do yet.",
                        }],
                        _ => [
                            rows,
                            div: {
                                key:   "foot",
                                class: "tm-foot",
                                body:  [counter, filters, clear],
                            },
                        ],
                    },
                ],
            },
            p: { class: "tm-info", body: "Double-click a todo to edit it." },
        ],
    },
};

//! ## The page
//!
//! The list is a thing (it has an id of its own), and the page shows it. Click it: each
//! click sends the program an event, the thing it reaches takes its next step, and the page
//! is sent what changed.

todomvc: Todos: { id };

page: BrowserPage: { id, view: todomvc };
"#;

/// `connected` (`html.graph`'s list of the browsers that open the page), along a path.
const CONNECTED: Step = Step::Name("connected");

/// Where the page goes in the place it is shown in.
const PAGE: [At; 1] = [At::Place(0)];
/// The page at the start, as the browser is sent it.
const FIRST_PAGE: &str = "<div class=\"tm\" data-theme=\"light\" id=\"todoapp\"><style>body { margin: 0; }\
     \n.tm { background: var(--color-base-200); color: var(--color-base-content); \
     \n  min-height: 100%; padding: 1.5rem 1rem 2rem; font-family: ui-sans-serif, system-ui, sans-serif; }\
     \n.tm-head { max-width: 36rem; margin: 0 auto 1rem; display: flex; align-items: center; justify-content: space-between; }\
     \n.tm-h1 { font-size: 3rem; font-weight: 200; letter-spacing: .05em; color: var(--color-primary); margin: 0; line-height: 1; }\
     \n.tm-theme { display: flex; gap: .4rem; align-items: center; cursor: pointer; opacity: .8; }\
     \n.tm-card { max-width: 36rem; margin: 0 auto; }\
     \n.tm-card .card-body { gap: .75rem; padding: 1rem; }\
     \n.tm-all { font-weight: 700; }\
     \n.tm-entry { display: flex; width: 100%; }\
     \n.tm-new { min-width: 0; flex: 1; }\
     \n.tm-edit-box { width: 100%; }\
     \n.tm-row { align-items: center; padding: .5rem .25rem; }\
     \n.tm-title { overflow-wrap: anywhere; cursor: text; user-select: none; padding: .25rem 0; }\
     \n.tm-done .tm-title { text-decoration: line-through; opacity: .5; }\
     \n.tm-destroy { opacity: .35; }\
     \n.tm-row:hover .tm-destroy, .tm-destroy:focus { opacity: 1; }\
     \n.tm-foot { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; justify-content: space-between; \
     \n  border-top: 1px solid var(--color-base-300); padding-top: .75rem; }\
     \n.tm-empty { opacity: .6; text-align: center; padding: .5rem; margin: 0; }\
     \n.tm-info { text-align: center; font-size: .8rem; opacity: .6; margin: 1rem 0 0; }\
     \n@media (max-width: 30rem) { .tm-foot { justify-content: center; } .tm-h1 { font-size: 2.25rem; } }\
     </style><header class=\"tm-head\"><h1 class=\"tm-h1\">todos</h1><label class=\"tm-theme\"><span>☀</span><input data-key=\"theme\" aria-label=\"Dark theme\" class=\"toggle toggle-sm\" name=\"\" onclick type=\"checkbox\"><span>☾</span></label></header>\
     <div class=\"card bg-base-100 shadow-sm tm-card\"><div class=\"card-body\">\
     <form data-key=\"new\" class=\"join tm-entry\" onsubmit><input aria-label=\"New todo\" autocomplete=\"off\" autofocus class=\"input join-item tm-new\" name=\"title\" placeholder=\"What needs to be done?\"><button class=\"btn btn-primary join-item\">Add</button></form>\
     <p data-key=\"empty\" class=\"tm-empty\">Nothing to do yet.</p>\
     </div></div><p class=\"tm-info\">Double-click a todo to edit it.</p></div>";
/// `tm_style`, joined: the page's own styles.
const TM_STYLE: &str = "body { margin: 0; }\
     \n.tm { background: var(--color-base-200); color: var(--color-base-content); \
     \n  min-height: 100%; padding: 1.5rem 1rem 2rem; font-family: ui-sans-serif, system-ui, sans-serif; }\
     \n.tm-head { max-width: 36rem; margin: 0 auto 1rem; display: flex; align-items: center; justify-content: space-between; }\
     \n.tm-h1 { font-size: 3rem; font-weight: 200; letter-spacing: .05em; color: var(--color-primary); margin: 0; line-height: 1; }\
     \n.tm-theme { display: flex; gap: .4rem; align-items: center; cursor: pointer; opacity: .8; }\
     \n.tm-card { max-width: 36rem; margin: 0 auto; }\
     \n.tm-card .card-body { gap: .75rem; padding: 1rem; }\
     \n.tm-all { font-weight: 700; }\
     \n.tm-entry { display: flex; width: 100%; }\
     \n.tm-new { min-width: 0; flex: 1; }\
     \n.tm-edit-box { width: 100%; }\
     \n.tm-row { align-items: center; padding: .5rem .25rem; }\
     \n.tm-title { overflow-wrap: anywhere; cursor: text; user-select: none; padding: .25rem 0; }\
     \n.tm-done .tm-title { text-decoration: line-through; opacity: .5; }\
     \n.tm-destroy { opacity: .35; }\
     \n.tm-row:hover .tm-destroy, .tm-destroy:focus { opacity: 1; }\
     \n.tm-foot { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; justify-content: space-between; \
     \n  border-top: 1px solid var(--color-base-300); padding-top: .75rem; }\
     \n.tm-empty { opacity: .6; text-align: center; padding: .5rem; margin: 0; }\
     \n.tm-info { text-align: center; font-size: .8rem; opacity: .6; margin: 1rem 0 0; }\
     \n@media (max-width: 30rem) { .tm-foot { justify-content: center; } .tm-h1 { font-size: 2.25rem; } }";
/// What the card shows when there is no todo.
const EMPTY: &str = "<p data-key=\"empty\" class=\"tm-empty\">Nothing to do yet.</p>";
/// What the foot shows when no todo is done.
const SPACER: &str = "<span data-key=\"spacer\" class=\"tm-spacer\"></span>";
/// A todo's button that deletes it.
const DESTROY: &str = "<button data-key=\"destroy\" aria-label=\"Delete\" class=\"btn btn-sm btn-ghost btn-square tm-destroy\" onclick>✕</button>";

/// `Filter: in ["all", "active", "completed"]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    All,
    Active,
    Completed,
}

/// `NewTodo`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NewTodo {
    pub value: String,
}

/// `ShowOnly`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShowOnly {
    pub filter: Filter,
}

/// `MarkAll`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarkAll {
    pub done: bool,
}

/// `Mark`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mark {
    pub done: bool,
}

/// `SaveEdit`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SaveEdit {
    pub value: String,
}

/// `EditKey`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EditKey {
    pub value: String,
}

/// `NewTodo | ShowOnly | SwitchTheme`: what `Todos` hears.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TodosEvent {
    NewTodo(NewTodo),
    ShowOnly(ShowOnly),
    SwitchTheme,
}

/// `Toggle | Mark | StartEdit | SaveEdit | EditKey | Destroy`: what a `Todo` hears.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TodoEvent {
    Toggle,
    Mark(Mark),
    StartEdit,
    SaveEdit(SaveEdit),
    EditKey(EditKey),
    Destroy,
}

/// `MarkAll | ClearCompleted`: what `every_todo` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EveryTodoEvent {
    MarkAll(MarkAll),
    ClearCompleted,
}

/// An event handed in, by the path of what hears it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `todomvc`.
    Todomvc(TodosEvent),
    /// Into `todomvc → added → k`: the todo keyed `k`.
    TodomvcAdded(u64, TodoEvent),
    /// Into `every_todo`, which every todo's `answer` steps over.
    EveryTodo(EveryTodoEvent),
    /// Into `connected`: a browser opened the page.
    Connected(Connected),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

/// A todo that is not deleted: what is kept of its events.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Todo {
    pub done: bool,
    pub editing: bool,
    /// The newest words saved, trimmed (the words it was added with, at first).
    pub words: String,
}

/// The program running.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `todomvc.theme` is `"dark"`: an odd number of `SwitchTheme`s.
    todomvc_theme: bool,
    /// `todomvc.filter`.
    todomvc_filter: Filter,
    /// How many events `todomvc` has heard: the key of the next todo.
    todomvc_heard: u64,
    /// `todomvc.added`, less the todos deleted.
    todomvc_added: BTreeMap<u64, Todo>,
}

/// What the card's body is worked out from, as it was before an event that can change it.
struct BodyWas {
    todomvc_added: BTreeMap<u64, Todo>,
    todomvc_filter: Filter,
}

/// `todomvc.left` of these todos: those not done.
fn left_of(todos: &BTreeMap<u64, Todo>) -> usize {
    todos.values().filter(|row| !row.done).count()
}

/// Whether the filter shows a todo (`visible`'s test).
const fn shown(filter: Filter, row: &Todo) -> bool {
    match filter {
        Filter::Active => !row.done,
        Filter::Completed => row.done,
        Filter::All => true,
    }
}

/// The path of a node inside the card's body: `todoapp`, its third node (the card), the
/// card's first (its body), then `steps`.
fn in_card<const N: usize>(steps: [At; N]) -> Vec<At> {
    let mut at = vec![At::Key("todoapp".into()), At::Place(2), At::Place(0)];
    at.extend(steps);
    at
}

/// A step to the node known by `key`.
fn key(key: impl ToString) -> At {
    At::Key(key.to_string())
}

const fn toggle_all_class(left: usize) -> &'static str {
    if left == 0 { "btn join-item tm-all btn-success" } else { "btn join-item tm-all" }
}

/// "Toggle all", as the browser is sent it.
fn toggle_all_html(left: usize) -> String {
    format!(
        "<button data-key=\"toggle-all\" aria-label=\"Mark all as complete\" class=\"{}\" onclick title=\"Mark all as complete\" type=\"button\">✓</button>",
        toggle_all_class(left)
    )
}

const fn todo_class(row: &Todo) -> &'static str {
    match (row.editing, row.done) {
        (true, _) => "list-row tm-row tm-editing",
        (false, true) => "list-row tm-row tm-done",
        (false, false) => "list-row tm-row",
    }
}

/// A todo's box to tick.
fn done_html(done: bool) -> String {
    format!(
        "<input data-key=\"done\" aria-label=\"Done\"{} class=\"checkbox\" name=\"\" onclick type=\"checkbox\">",
        if done { " checked" } else { "" }
    )
}

/// A todo's words.
fn title_html(words: &str) -> String {
    format!("<span data-key=\"title\" class=\"list-col-grow tm-title\" ondblclick title=\"Double-click to edit\">{}</span>", Escaped(words))
}

/// A todo's words being edited.
fn edit_html(words: &str) -> String {
    format!(
        "<form data-key=\"edit\" class=\"list-col-grow\" onsubmit><input data-key=\"box\" aria-label=\"Edit the todo\" autocomplete=\"off\" autofocus class=\"input input-primary tm-edit-box\" name=\"title\" onfocusout onkeydown value=\"{}\"></form>",
        Escaped(words)
    )
}

/// A todo as the browser is sent it: known by its key.
fn todo_html(k: u64, row: &Todo) -> String {
    let inside = match row.editing {
        true => edit_html(&row.words),
        false => format!("{}{}{DESTROY}", done_html(row.done), title_html(&row.words)),
    };
    format!("<li data-key=\"{k}\" class=\"{}\">{inside}</li>", todo_class(row))
}

/// What the counter says.
fn count_text(left: usize) -> String {
    format!("{left} {} left", if left == 1 { "item" } else { "items" })
}

const fn tab_class(open: bool) -> &'static str {
    if open { "tab tab-active" } else { "tab" }
}

/// The filters' tabs: each one's key, its words, and the filter it shows.
const TABS: [(&str, &str, Filter); 3] = [("all", "All", Filter::All), ("active", "Active", Filter::Active), ("completed", "Completed", Filter::Completed)];

fn clear_text(completed: usize) -> String {
    format!("Clear completed ({completed})")
}

/// "Clear completed", or the spacer in its place when no todo is done.
fn clear_html(completed: usize) -> String {
    match completed {
        0 => SPACER.to_string(),
        n => format!("<button data-key=\"clear\" class=\"btn btn-sm btn-ghost\" onclick>{}</button>", clear_text(n)),
    }
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { todomvc_theme: false, todomvc_filter: Filter::All, todomvc_heard: 0, todomvc_added: BTreeMap::new() }
    }

    /// Sends what the program sends before any event: the page whole.
    pub fn start(&mut self, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        browser(&[], Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.to_string() });
    }

    /// Hands in one event and handles what it causes: what goes to the browser goes to
    /// `browser`, what goes to the program's own outside things to `out`.
    pub fn handle(&mut self, e: In, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        match e {
            In::Todomvc(TodosEvent::NewTodo(n)) => {
                let was = self.body_was();
                let k = self.todomvc_heard;
                self.todomvc_heard += 1;
                let words = n.value.trim();
                if !words.is_empty() {
                    self.todomvc_added.insert(k, Todo { done: false, editing: false, words: words.to_string() });
                }
                self.body_changes(&was, browser);
            }
            In::Todomvc(TodosEvent::ShowOnly(show)) => {
                let was = self.body_was();
                self.todomvc_heard += 1;
                self.todomvc_filter = show.filter;
                self.body_changes(&was, browser);
            }
            In::Todomvc(TodosEvent::SwitchTheme) => {
                self.todomvc_heard += 1;
                self.todomvc_theme = !self.todomvc_theme;
                let theme = if self.todomvc_theme { "dark" } else { "light" };
                browser(&[], Command::AttributeChange { at: vec![key("todoapp")], name: "data-theme".into(), value: Value::Text(theme.into()) });
                let at = vec![key("todoapp"), At::Place(1), At::Place(1), key("theme")];
                let value = if self.todomvc_theme { Value::On } else { Value::Off };
                browser(&[], Command::AttributeChange { at, name: "checked".into(), value });
            }
            In::TodomvcAdded(k, e) => {
                let was = self.body_was();
                let Some(row) = self.todomvc_added.get_mut(&k) else { return };
                match e {
                    TodoEvent::Toggle => row.done = !row.done,
                    TodoEvent::Mark(m) => row.done = m.done,
                    TodoEvent::StartEdit => row.editing = true,
                    TodoEvent::SaveEdit(save) => match save.value.trim() {
                        // words saved empty: deleted, for good
                        "" => {
                            self.todomvc_added.remove(&k);
                        }
                        words => {
                            row.words = words.to_string();
                            row.editing = false;
                        }
                    },
                    TodoEvent::EditKey(key) => {
                        if key.value == "Escape" {
                            row.editing = false;
                        }
                    }
                    TodoEvent::Destroy => {
                        self.todomvc_added.remove(&k);
                    }
                }
                self.body_changes(&was, browser);
            }
            // every todo answers: a `Mark` to itself, or `Destroy` when it is done
            In::EveryTodo(e) => {
                let was = self.body_was();
                match e {
                    EveryTodoEvent::MarkAll(all) => {
                        for row in self.todomvc_added.values_mut() {
                            row.done = all.done;
                        }
                    }
                    EveryTodoEvent::ClearCompleted => self.todomvc_added.retain(|_, row| !row.done),
                }
                self.body_changes(&was, browser);
            }
            In::Connected(_) => browser(&[], Command::Insertion { at: PAGE.to_vec(), html: self.page_html() }),
        }
    }

    /// `todomvc.left`: the todos not done.
    fn left(&self) -> usize {
        left_of(&self.todomvc_added)
    }

    /// What the card's body is worked out from, as it is now: kept at the start of an event
    /// that can change it.
    fn body_was(&self) -> BodyWas {
        BodyWas { todomvc_added: self.todomvc_added.clone(), todomvc_filter: self.todomvc_filter }
    }

    /// The commands that change the card's body from what it showed (worked out from `was`) to
    /// what it shows now, in `Diff`'s order.
    fn body_changes(&self, was: &BodyWas, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let (all, left) = (self.todomvc_added.len(), self.left());
        let (was_all, was_left) = (was.todomvc_added.len(), left_of(&was.todomvc_added));
        // the nodes whose key is gone: the list and the foot, or the words for no todo
        match (was_all, all) {
            (1.., 0) => {
                browser(&[], Command::Removal { at: in_card([key("todo-list")]) });
                browser(&[], Command::Removal { at: in_card([key("foot")]) });
            }
            (0, 1..) => browser(&[], Command::Removal { at: in_card([key("empty")]) }),
            _ => {}
        }
        // the box a new todo is typed in: "toggle all" comes and goes with the todos
        match (was_all, all) {
            (1.., 0) => browser(&[], Command::Removal { at: in_card([key("new"), key("toggle-all")]) }),
            (0, 1..) => browser(&[], Command::Insertion { at: in_card([key("new"), At::Place(0)]), html: toggle_all_html(left) }),
            (1.., 1..) if (was_left == 0) != (left == 0) => {
                let value = Value::Text(toggle_all_class(left).into());
                browser(&[], Command::AttributeChange { at: in_card([key("new"), key("toggle-all")]), name: "class".into(), value });
            }
            _ => {}
        }
        // then the list and the foot, or the words for no todo
        match (was_all, all) {
            (0, 0) => {}
            (_, 0) => browser(&[], Command::Insertion { at: in_card([At::Place(1)]), html: EMPTY.to_string() }),
            (0, _) => {
                browser(&[], Command::Insertion { at: in_card([At::Place(1)]), html: self.list_html() });
                browser(&[], Command::Insertion { at: in_card([At::Place(2)]), html: self.foot_html(left) });
            }
            _ => {
                self.rows_changes(was, browser);
                self.foot_changes(was, (was_all, was_left), left, browser);
            }
        }
    }

    /// The rows shown: those gone are taken out, then each shown now is changed where it is or
    /// put in at its place.
    fn rows_changes(&self, was: &BodyWas, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let (filter, was_filter) = (self.todomvc_filter, was.todomvc_filter);
        for (k, was_row) in &was.todomvc_added {
            if shown(was_filter, was_row) && !self.todomvc_added.get(k).is_some_and(|row| shown(filter, row)) {
                browser(&[], Command::Removal { at: in_card([key("todo-list"), key(k)]) });
            }
        }
        for (place, (&k, row)) in self.todomvc_added.iter().filter(|(_, row)| shown(filter, row)).enumerate() {
            match was.todomvc_added.get(&k).filter(|was_row| shown(was_filter, was_row)) {
                Some(was_row) => Self::todo_changes(k, was_row, row, browser),
                None => browser(&[], Command::Insertion { at: in_card([key("todo-list"), At::Place(place as u32)]), html: todo_html(k, row) }),
            }
        }
    }

    /// One todo shown before and now: its class, then what is inside it.
    fn todo_changes(k: u64, was: &Todo, row: &Todo, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let at = |steps: &[&str]| {
            let mut at = in_card([key("todo-list"), key(k)]);
            at.extend(steps.iter().map(key));
            at
        };
        if todo_class(was) != todo_class(row) {
            browser(&[], Command::AttributeChange { at: at(&[]), name: "class".into(), value: Value::Text(todo_class(row).into()) });
        }
        match (was.editing, row.editing) {
            (true, true) => {
                if was.words != row.words {
                    browser(&[], Command::AttributeChange { at: at(&["edit", "box"]), name: "value".into(), value: Value::Text(row.words.clone()) });
                }
            }
            (false, false) => {
                if was.done != row.done {
                    let value = if row.done { Value::On } else { Value::Off };
                    browser(&[], Command::AttributeChange { at: at(&["done"]), name: "checked".into(), value });
                }
                if was.words != row.words {
                    let mut at = at(&["title"]);
                    at.push(At::Place(0));
                    browser(&[], Command::TextChange { at, text: row.words.clone() });
                }
            }
            (false, true) => {
                for gone in ["done", "title", "destroy"] {
                    browser(&[], Command::Removal { at: at(&[gone]) });
                }
                let mut place = at(&[]);
                place.push(At::Place(0));
                browser(&[], Command::Insertion { at: place, html: edit_html(&row.words) });
            }
            (true, false) => {
                browser(&[], Command::Removal { at: at(&["edit"]) });
                for (n, html) in [done_html(row.done), title_html(&row.words), DESTROY.to_string()].into_iter().enumerate() {
                    let mut place = at(&[]);
                    place.push(At::Place(n as u32));
                    browser(&[], Command::Insertion { at: place, html });
                }
            }
        }
    }

    /// The foot: the counter, the filters' tabs, and "Clear completed" or the spacer.
    fn foot_changes(&self, was: &BodyWas, (was_all, was_left): (usize, usize), left: usize, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let completed = self.todomvc_added.len() - left;
        let was_completed = was_all - was_left;
        match (was_completed, completed) {
            (0, 1..) => browser(&[], Command::Removal { at: in_card([key("foot"), key("spacer")]) }),
            (1.., 0) => browser(&[], Command::Removal { at: in_card([key("foot"), key("clear")]) }),
            _ => {}
        }
        if left != was_left {
            browser(&[], Command::TextChange { at: in_card([key("foot"), key("todo-count"), At::Place(0)]), text: count_text(left) });
        }
        for (tab, _, filter) in TABS {
            let open = self.todomvc_filter == filter;
            if open != (was.todomvc_filter == filter) {
                let value = Value::Text(tab_class(open).into());
                browser(&[], Command::AttributeChange { at: in_card([key("foot"), key("filters"), key(tab)]), name: "class".into(), value });
            }
        }
        match (was_completed, completed) {
            (1.., 1..) if completed != was_completed => {
                browser(&[], Command::TextChange { at: in_card([key("foot"), key("clear"), At::Place(0)]), text: clear_text(completed) });
            }
            (0, 1..) | (1.., 0) => browser(&[], Command::Insertion { at: in_card([key("foot"), At::Place(2)]), html: clear_html(completed) }),
            _ => {}
        }
    }

    /// The list of the todos shown, as the browser is sent it.
    fn list_html(&self) -> String {
        let mut html = "<ul class=\"list\" id=\"todo-list\">".to_string();
        for (&k, row) in self.todomvc_added.iter().filter(|(_, row)| shown(self.todomvc_filter, row)) {
            html.push_str(&todo_html(k, row));
        }
        html.push_str("</ul>");
        html
    }

    /// The foot, as the browser is sent it.
    fn foot_html(&self, left: usize) -> String {
        let mut html = format!(
            "<div data-key=\"foot\" class=\"tm-foot\"><span class=\"badge badge-primary badge-soft\" id=\"todo-count\">{}</span><div data-key=\"filters\" class=\"tabs tabs-box tabs-sm\" role=\"tablist\">",
            count_text(left)
        );
        for (tab, words, filter) in TABS {
            let class = tab_class(self.todomvc_filter == filter);
            html.push_str(&format!("<button data-key=\"{tab}\" class=\"{class}\" onclick role=\"tab\" type=\"button\">{words}</button>"));
        }
        html.push_str("</div>");
        html.push_str(&clear_html(self.todomvc_added.len() - left));
        html.push_str("</div>");
        html
    }

    /// The page as it is now, as a browser that connects is sent it.
    fn page_html(&self) -> String {
        let (theme, checked) = if self.todomvc_theme { ("dark", " checked") } else { ("light", "") };
        let mut html = format!(
            "<div class=\"tm\" data-theme=\"{theme}\" id=\"todoapp\"><style>{TM_STYLE}</style><header class=\"tm-head\"><h1 class=\"tm-h1\">todos</h1>\
             <label class=\"tm-theme\"><span>☀</span><input data-key=\"theme\" aria-label=\"Dark theme\"{checked} class=\"toggle toggle-sm\" name=\"\" onclick type=\"checkbox\">\
             <span>☾</span></label></header><div class=\"card bg-base-100 shadow-sm tm-card\"><div class=\"card-body\"><form data-key=\"new\" class=\"join tm-entry\" onsubmit>"
        );
        let left = self.left();
        if !self.todomvc_added.is_empty() {
            html.push_str(&toggle_all_html(left));
        }
        html.push_str(
            "<input aria-label=\"New todo\" autocomplete=\"off\" autofocus class=\"input join-item tm-new\" name=\"title\" placeholder=\"What needs to be done?\">\
             <button class=\"btn btn-primary join-item\">Add</button></form>",
        );
        match self.todomvc_added.is_empty() {
            true => html.push_str(EMPTY),
            false => {
                html.push_str(&self.list_html());
                html.push_str(&self.foot_html(left));
            }
        }
        html.push_str("</div></div><p class=\"tm-info\">Double-click a todo to edit it.</p></div>");
        html
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    // (no element is an `EventHandler`: each sends by its handler fields, which this host does
    // not route)
    const LISTEN: &'static [Listen] = &[];

    fn start(&mut self, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        App::start(self, commands, out);
    }

    fn browser(&mut self, at: &[Step], event: BrowserEvent, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        let e = match (at, event) {
            ([CONNECTED], BrowserEvent::Connected(c)) => In::Connected(c),
            // an element no longer on the page, or an event nothing there hears
            _ => return,
        };
        self.handle(e, commands, out);
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::{App as Evaluated, Sent};
    use graph_compiler::book::include::Files;
    use graph_html::commands;

    /// Where the program's `include` is read from.
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../graph-web/examples");

    /// The commands one event sends.
    fn sent(app: &mut App, e: In) -> Vec<Command> {
        let mut cs = Vec::new();
        app.handle(e, &mut |to: &[Step], c| {
            assert!(to.is_empty());
            cs.push(c);
        }, &mut ());
        cs
    }

    fn new_todo(words: &str) -> In {
        In::Todomvc(TodosEvent::NewTodo(NewTodo { value: words.into() }))
    }

    fn show(filter: Filter) -> In {
        In::Todomvc(TodosEvent::ShowOnly(ShowOnly { filter }))
    }

    /// The todos, each `[key, words, done, editing]`, as the language writes them.
    fn todos(app: &App) -> String {
        let rows: Vec<String> = app.todomvc_added.iter().map(|(k, t)| format!("[{k}, {:?}, {}, {}]", t.words, t.done, t.editing)).collect();
        format!("[{}]", rows.join(", "))
    }

    /// A todo added, ticked, edited and deleted; the page follows.
    #[test]
    fn the_list_and_its_page() {
        let mut app = App::new();
        let mut first = Vec::new();
        app.start(&mut |_: &[Step], c| first.push(c), &mut ());
        assert_eq!(first, [Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.into() }]);
        assert_eq!(app.page_html(), FIRST_PAGE);
        // the first todo: the words for none go, "toggle all", the list and the foot come
        let cs = sent(&mut app, new_todo("  Buy milk "));
        assert_eq!(cs.len(), 4);
        assert_eq!(cs[0], Command::Removal { at: in_card([key("empty")]) });
        sent(&mut app, new_todo("Walk the dog"));
        // empty words add nothing, and the key goes on
        assert_eq!(sent(&mut app, new_todo("  ")), []);
        assert_eq!(todos(&app), r#"[[0, "Buy milk", false, false], [1, "Walk the dog", false, false]]"#);
        let cs = sent(&mut app, In::TodomvcAdded(0, TodoEvent::Toggle));
        assert_eq!(cs[2], Command::Removal { at: in_card([key("foot"), key("spacer")]) });
        assert_eq!(cs[3], Command::TextChange { at: in_card([key("foot"), key("todo-count"), At::Place(0)]), text: "1 item left".into() });
        // a todo shown by none of the filter's tabs leaves the list
        assert_eq!(sent(&mut app, show(Filter::Active))[0], Command::Removal { at: in_card([key("todo-list"), key(0)]) });
        sent(&mut app, In::TodomvcAdded(1, TodoEvent::StartEdit));
        let cs = sent(&mut app, In::TodomvcAdded(1, TodoEvent::SaveEdit(SaveEdit { value: "  ".into() })));
        // (none left: "toggle all" says so first, then the row goes)
        assert_eq!(cs[1], Command::Removal { at: in_card([key("todo-list"), key(1)]) });
        assert_eq!(todos(&app), r#"[[0, "Buy milk", true, false]]"#);
        // a todo gone takes nothing
        assert_eq!(sent(&mut app, In::TodomvcAdded(1, TodoEvent::Toggle)), []);
        sent(&mut app, In::EveryTodo(EveryTodoEvent::ClearCompleted));
        assert_eq!(app.page_html(), FIRST_PAGE);
        // the theme's two attributes
        let cs = sent(&mut app, In::Todomvc(TodosEvent::SwitchTheme));
        assert_eq!(cs[0], Command::AttributeChange { at: vec![key("todoapp")], name: "data-theme".into(), value: Value::Text("dark".into()) });
        assert_eq!(app.todomvc_heard, 5);
    }

    /// The event as the evaluator is handed it: the input and the event's text.
    pub(crate) fn text(e: &In) -> (String, String) {
        let quoted = |s: &str| format!("{s:?}");
        let filter = |f: Filter| match f {
            Filter::All => "all",
            Filter::Active => "active",
            Filter::Completed => "completed",
        };
        match e {
            In::Todomvc(TodosEvent::NewTodo(n)) => ("todomvc".into(), format!("NewTodo: {{ value: {} }}", quoted(&n.value))),
            In::Todomvc(TodosEvent::ShowOnly(s)) => ("todomvc".into(), format!("ShowOnly: {{ filter: {:?} }}", filter(s.filter))),
            In::Todomvc(TodosEvent::SwitchTheme) => ("todomvc".into(), "SwitchTheme".into()),
            In::TodomvcAdded(k, e) => {
                let e = match e {
                    TodoEvent::Toggle => "Toggle".into(),
                    TodoEvent::Mark(m) => format!("Mark: {{ done: {} }}", m.done),
                    TodoEvent::StartEdit => "StartEdit".into(),
                    TodoEvent::SaveEdit(s) => format!("SaveEdit: {{ value: {} }}", quoted(&s.value)),
                    TodoEvent::EditKey(s) => format!("EditKey: {{ value: {} }}", quoted(&s.value)),
                    TodoEvent::Destroy => "Destroy".into(),
                };
                (format!("todomvc → added → {k}"), e)
            }
            In::EveryTodo(EveryTodoEvent::MarkAll(m)) => ("every_todo".into(), format!("MarkAll: {{ done: {} }}", m.done)),
            In::EveryTodo(EveryTodoEvent::ClearCompleted) => ("every_todo".into(), "ClearCompleted".into()),
            In::Connected(_) => ("connected".into(), "Connected: { conn: page.id }".into()),
        }
    }

    /// A run of TodoMVC: todos added (one with no words), ticked, edited (kept, forgotten with
    /// Escape, saved empty), shown by each filter, all marked done and not, cleared, deleted,
    /// the theme switched, and browsers that connect.
    pub(crate) fn script() -> Vec<In> {
        let row = |k: u64, e: TodoEvent| In::TodomvcAdded(k, e);
        let save = |words: &str| TodoEvent::SaveEdit(SaveEdit { value: words.into() });
        let key = |k: &str| TodoEvent::EditKey(EditKey { value: k.into() });
        let mark_all = |done| In::EveryTodo(EveryTodoEvent::MarkAll(MarkAll { done }));
        vec![
            new_todo("  Buy milk "),
            new_todo("Walk the dog"),
            new_todo("   "),
            row(0, TodoEvent::Toggle),
            row(0, TodoEvent::Toggle),
            row(1, TodoEvent::StartEdit),
            row(1, key("a")),
            row(1, key("Escape")),
            row(1, TodoEvent::StartEdit),
            row(1, save(" Walk the <cat> ")),
            row(1, save("Walk \"the\" cat")),
            row(0, TodoEvent::Toggle),
            In::Connected(Connected {}),
            show(Filter::Active),
            show(Filter::Completed),
            row(0, TodoEvent::Toggle),
            new_todo("Read"),
            show(Filter::All),
            mark_all(true),
            show(Filter::Active),
            mark_all(false),
            In::Todomvc(TodosEvent::SwitchTheme),
            row(0, TodoEvent::Mark(Mark { done: true })),
            row(5, TodoEvent::Toggle),
            In::Connected(Connected {}),
            In::EveryTodo(EveryTodoEvent::ClearCompleted),
            new_todo("Write"),
            row(9, TodoEvent::StartEdit),
            row(9, save("  ")),
            row(1, TodoEvent::Destroy),
            row(1, TodoEvent::Toggle),
            show(Filter::Completed),
            new_todo("Last"),
            In::Todomvc(TodosEvent::SwitchTheme),
            In::Connected(Connected {}),
        ]
    }

    /// What the evaluator sent, as the commands each `Patch` holds, in order.
    pub(crate) fn evaluated(ev: &mut Evaluated, sent: &[Sent], what: &str) -> Vec<Command> {
        let mut out = Vec::new();
        for s in sent {
            assert_eq!((s.kind().as_str(), s.to().as_str()), ("Patch", "browser"), "{what}: {s}");
            let changes = s.field("changes").unwrap().clone();
            let h = ev.value_of(&changes).unwrap_or_else(|e| panic!("{e}"));
            let p = ev.program().unwrap();
            out.extend(commands::read(p, &h).unwrap_or_else(|e| panic!("{e}")));
        }
        out
    }

    /// Slow checks, the full tier (README, "Tests"): `cargo test --workspace -- --ignored slow::`.
    mod slow {
        use super::*;

        /// The target and the evaluator agree, event by event: the same commands, and the same
        /// todos, filter, theme and count left.
        #[test]
        #[ignore = "slow: the full tier"]
        fn the_target_and_the_evaluator_agree() {
            let (mut ev, first) = Evaluated::with_files(PROGRAM, Some(DIR.into()), Files::Read).unwrap_or_else(|e| panic!("{e}"));
            let mut app = App::new();
            let mut start = Vec::new();
            app.start(&mut |_: &[Step], c| start.push(c), &mut ());
            assert_eq!(start, evaluated(&mut ev, &first, "the start"));
            for e in script() {
                let (input, text) = text(&e);
                let what = format!("{input} ← {text}");
                let connects = matches!(e, In::Connected(_));
                let cs = sent(&mut app, e);
                let back = ev.handle_into(&input, &text).unwrap_or_else(|err| panic!("{what}: {err}"));
                // (the evaluator answers a browser that connects with a page of an earlier
                // round when the page's view is a thing, TODO.md: the page is checked against
                // `page_html` of the program as it is instead)
                if connects {
                    assert_eq!(cs, [Command::Insertion { at: PAGE.to_vec(), html: app.page_html() }]);
                    assert_eq!(evaluated(&mut ev, &back, &what).len(), 1, "{what}");
                    continue;
                }
                assert_eq!(cs, evaluated(&mut ev, &back, &what), "{what}");
                let mut show = |x: &str| ev.show(x).unwrap_or_else(|err| panic!("{what}: {x}: {err}"));
                assert_eq!(todos(&app), show("[[k, t.words, t.done, t.editing] for [k, t] in todomvc.todos.pairs]"), "{what}");
                assert_eq!(app.left().to_string(), show("todomvc.left"), "{what}");
                assert_eq!(format!("{:?}", if app.todomvc_theme { "dark" } else { "light" }), show("todomvc.theme"), "{what}");
            }
        }
    }
}
