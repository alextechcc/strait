//! Target: TodoMVC (`crates/graph-web/examples/todomvc.graph`) as question 133 made it: its
//! elements take the browser's events and send the value around them its own kinds (a todo's
//! box `Toggle`, its words `StartEdit`, its button `Destroy`, its edit box and form `EditKey`
//! and `SaveEdit`; a tab `ShowOnly`), the list takes the entry form's `Submit` itself, and
//! "toggle all" and "clear completed" send to the topic every todo answers. Hand-written first
//! (2026-12-03); the generator writes it (README, rules T1–T9).
//!
//! - **`In` by path**, as the generated app has it: the list `In::Todomvc(TodosEvent)`, a todo
//!   `In::TodomvcAdded(k, TodoEvent)`, and each element that takes the browser's events its
//!   own variant with the browser's event (`In::TodomvcAddedDoneBox(k, Click)`); `LISTEN` names
//!   them, and `browser` routes what the browser reports at their paths.
//! - **An element's event is the kind it sends**: a row's elements are handled as the todo
//!   handles its kind (`todo`), the tabs as the list handles `ShowOnly` (`todos`), "toggle all"
//!   and "clear completed" as every todo handles the topic (`every_todo`): one method each for
//!   what takes the events, as a person writes it.
//! - **The todos are a `BTreeMap<u64, Todo>`** keyed by the events the list took
//!   (`todomvc_heard`); a todo deleted is dropped; `Filter` is an `enum` (T1–T3).
//! - **The card's body is one part** (T4, T8): compared from what it is worked out from as it
//!   was (`InnerWas`), in `Diff`'s order; "toggle all"'s class is a choice of two known texts by
//!   `left == 0` (`toggle_all_class`), compared by which it chooses, as is the class list it is
//!   written with (`["btn", "join-item", "tm-all", match left { 0 => "btn-success", _ => "" }]`).
//! - **Each node put in is a `const` or a function of what it reads** (T9).

use std::collections::BTreeMap;

/// The program this is the target of (`crates/graph-web/examples/todomvc.graph`).
pub const PROGRAM: &str = r###"// Generated from `todomvc.notebook` by `cargo graph program`: edit the notebook, not this file.
//! # TodoMVC
//!
//! The classic to-do list of [todomvc.com](https://todomvc.com): type a todo and press
//! Enter, tick it, tick them all, double-click one to change its words (Enter keeps them,
//! Escape forgets them, empty words delete the todo), delete one, see how many are left,
//! show all, the active or the completed ones, and clear the completed ones.
//!
//! The page is a program that runs on events (book, "State: events in, events out"): its
//! elements are data (structs from the HTML library), and what happens is **events**. The
//! browser's events (`Click`, `Submit`, `KeyDown`, …) happen at an element and go to the
//! nearest value around it on the page that takes them (the element itself first), as the
//! browser's own events pass up to the elements around. A value takes the kinds its `match
//! event` names (or the set its `event` is narrowed to): it is an `EventHandler`, a value step by
//! step over what it took. Where a value makes an event of the program's own, it is with
//! `send`, and an event sent with no `to` goes, likewise, to the nearest value around the
//! sender that takes it. The notebook runs the program and hands it each event the page
//! reports, so the page can be clicked; what comes back is the commands that change the page
//! where it changed. Its look is daisyUI's: a `card`, an `input` joined to buttons,
//! `checkbox`es, `tabs`, a `badge`, and a `toggle` for the light and dark themes.
//!
//! ## The HTML library
//!
//! Elements are structs (`Li: { class: "…", inner: … }`), daisyUI's components too
//! (`{ ..Btn, look: "ghost" }`): a component is the element it narrows, and its own fields
//! (`look`, a todo's `done`) are never written into the page. It is in a tab of its own.

include "../../graph-html/html.graph";

//! ## The events
//!
//! The program's own kinds, each carrying the id of its kind (`id`). A todo's elements send
//! it what happened to them (`Toggle`, `StartEdit`, `SaveEdit` with the words, `EditKey` with
//! the key, `Destroy`), with no `to`: the nearest thing around them that takes them is the
//! todo. A filter's tab sends `ShowOnly`, which the list takes. `MarkAll` and
//! `ClearCompleted` go to every todo at once, through the topic `every_todo`; `MarkAll` says
//! whether they are all to be done.

Filter:   in ["all", "active", "completed"];
ShowOnly: { id, filter: Filter };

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
//! A todo is the `li` it shows. It is done after an odd number of ticks, or as the newest
//! `Mark` says: an `EventHandler`, each step reading the value one step ago (`state`). When
//! every todo is asked something (`every_todo`), it answers itself (`answer`, which steps over
//! that topic): a `Mark`, or `Destroy` when it is done and the completed ones are cleared. Its
//! words are the newest ones saved, and it is being edited after a double-click until the words
//! are saved or Escape is pressed. Words saved empty delete it, for good, as `Destroy` does. It
//! reads its events by walking them as well as by matching `event`, so it says the kinds it
//! takes once, by narrowing `event`.
//!
//! Its box, its words and its delete button each take the browser's event on themselves and
//! send the todo the program's own (`done_box`, `words_shown`, `destroy`; not `title`, which is
//! an attribute HTML knows for every element: a field of the todo named so would be written
//! as its tooltip). They are written with
//! daisyUI's classes, not as copies of its components (`{ ..Checkbox, … }`): a copy takes the
//! events of what it copies, so its own `match event` would take nothing. Double-click the words to
//! edit them: the row is then a form with one box (`edit_form`, `edit_box`), which keeps the
//! words on Enter (the form's `Submit`) or when it loses the focus (`FocusOut`), and forgets
//! them on Escape (`KeyDown`).

Todo: EventHandler: Li: {
    added:  Str,
    event: Init | Toggle | Mark | StartEdit | SaveEdit | EditKey | Destroy,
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
        saved
        for saved: SaveEdit in events
        for keep in match saved.value.trim { "" => [saved], _ => [] }
    ].len > 0,

    // its elements: each takes the browser's event and sends the todo its own
    done_box: Input: EventHandler: {
        id,
        key:        "done",
        type:       "checkbox",
        class:      "checkbox",
        checked:    done,
        aria_label: "Done",
        send:       match event { Click => Toggle, _ => None },
    },
    words_shown: EventHandler: Span: {
        id,
        key:   "title",
        class: "list-col-grow tm-title",
        title: "Double-click to edit",
        inner: words,
        send:  match event { DblClick => StartEdit, _ => None },
    },
    destroy: Button: EventHandler: {
        id,
        class:      "btn btn-ghost btn-sm btn-square tm-destroy",
        key:        "destroy",
        aria_label: "Delete",
        inner:      "✕",
        send:       match event { Click => Destroy, _ => None },
    },
    edit_box: EventHandler: Input: {
        id,
        key:          "box",
        class:        "input input-primary tm-edit-box",
        name:         "title",
        value:        words,
        aria_label:   "Edit the todo",
        autofocus:    true,
        autocomplete: "off",
        send: match event {
            k: KeyDown  => EditKey: { value: k.key },
            f: FocusOut => SaveEdit: { value: f.target.value },
            _           => None,
        },
    },
    edit_form: EventHandler: Form: {
        id,
        key:   "edit",
        class: "list-col-grow",
        inner: edit_box,
        send: match event {
            posted: Submit => SaveEdit: { value: posted.target.value },
            _              => None,
        },
    },

    class: match editing {
        true => "list-row tm-row tm-editing",
        false => match done {
            true  => "list-row tm-row tm-done",
            false => "list-row tm-row",
        },
    },
    inner: match editing {
        true  => [edit_form],
        false => [done_box, words_shown, destroy],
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

/// One of the filters: a tab, open when it is the one shown. A click on it sends the list a
/// `ShowOnly`, with no `to`: the list is the nearest thing around the tab that takes it.
FilterTab: EventHandler: Button: {
    words:  Str,
    filter: Filter,
    open:   Bool,
    key:    filter,
    role:   "tab",
    type:   "button",
    class:  match open { true => "tab tab-active", false => "tab" },
    inner:  words,
    send:   match event { Click => ShowOnly: { filter }, _ => None },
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
//! The list takes the todos typed and the filters (the set it narrows `event` to; it walks its `events`):
//! the entry form's `Submit` (the browser's, with what was typed as `target.value`: the list is
//! the nearest thing around the form that takes it, so no event of the program's own is made
//! for it), and each tab's `ShowOnly`. Each `Submit` with words makes a todo, keyed by where its
//! event is among the events the list heard (`k`, which never changes), in the order they were
//! added; words are trimmed, and empty words add nothing. A deleted todo is left out. Which
//! todos are shown is the newest `ShowOnly`'s. The theme is dark after an odd number of clicks
//! on its switch, which counts them itself (`event: Init | Click`): the list reads the count.
//! A part of the page that comes and goes has a `key` (`"empty"`, `"foot"`, `"spacer"`): the
//! page then follows what is inside its element as one part, by key (book, "Changing the page
//! in place").

Todos: EventHandler: Div: {
    event: Init | Submit | ShowOnly,
    added: OrderedMap: { pairs: [
        [k, Todo: { id: id[k], added: n.target.value.trim }]
        for [k, n: Submit] in events.reversed.enumerated
        for keep in match n.target.value.trim { "" => [], _ => [n] }
    ] },
    todos: OrderedMap: { pairs: [pair for pair: [_, { deleted: false }] in added.pairs] },
    left: [t for t: { done: false } in todos.values].len,
    completed: todos.values.len - left,
    filter: match [show for show: ShowOnly in events] {
        [show, ..] => show.filter,
        []         => "all",
    },
    theme: match theme_box.events.len % 2 { 0 => "light", _ => "dark" },
    visible: OrderedMap: { pairs: match filter {
        "active"    => [pair for pair: [_, { done: false }] in todos.pairs],
        "completed" => [pair for pair: [_, { done: true }] in todos.pairs],
        _           => todos.pairs,
    } },

    // "toggle all": all done, unless all are done already
    toggle_all: Button: EventHandler: {
        id,
        class: ["btn", "join-item", "tm-all", match left { 0 => "btn-success", _ => "" }],
        inner: "✓",
        key: "toggle-all",
        type: "button",
        title: "Mark all as complete",
        aria_label: "Mark all as complete",
        send: match event {
            Click => MarkAll: { to: every_todo, done: left > 0 },
            _     => None,
        },
    },

    // the box a new todo is typed in, with "toggle all" before it (only when there are todos)
    // and "Add" after it
    entry: Form: {
        key:   "new",
        class: "join tm-entry",
        inner: [
            ..match todos.values.len { 0 => [], _ => [toggle_all] },
            Input: {
                class:        "input join-item tm-new",
                name:         "title",
                placeholder:  "What needs to be done?",
                aria_label:   "New todo",
                autofocus:    true,
                autocomplete: "off",
            },
            { ..Btn, color: "primary", more_classes: ["join-item"], inner: "Add" },
        ],
    },

    rows: Ul: { id: "todo-list", class: "list", inner: KeyedRows: { rows: visible } },

    counter: {
        ..Badge,
        look:  "soft",
        color: "primary",
        id:    "todo-count",
        inner: f"{left} {match left { 1 => \"item\", _ => \"items\" }} left",
    },

    // the filters' tabs, each a thing of its own (the field it is made at, `todomvc → all_tab`)
    all_tab: FilterTab: { id, words: "All", filter: "all", open: ^filter == "all" },
    active_tab: FilterTab: {
        id,
        words:  "Active",
        filter: "active",
        open:   ^filter == "active",
    },
    completed_tab: FilterTab: {
        id,
        words:  "Completed",
        filter: "completed",
        open:   ^filter == "completed",
    },
    filters: Div: {
        key:   "filters",
        role:  "tablist",
        class: "tabs tabs-box tabs-sm",
        inner: [all_tab, active_tab, completed_tab],
    },

    clear_completed: Button: EventHandler: {
        id,
        class: "btn btn-ghost btn-sm",
        key:   "clear",
        inner: f"Clear completed ({completed})",
        send:  match event { Click => ClearCompleted: { to: every_todo }, _ => None },
    },
    clear: match completed {
        0 => Span: { key: "spacer", class: "tm-spacer", inner: "" },
        _ => clear_completed,
    },

    theme_box: Input: EventHandler: {
        id,
        event:      Init | Click,
        type:       "checkbox",
        class:      "toggle toggle-sm",
        checked:    theme == "dark",
        key:        "theme",
        aria_label: "Dark theme",
    },
    theme_switch: Label: {
        class: "tm-theme",
        inner: [Span: { inner: "☀" }, theme_box, Span: { inner: "☾" }],
    },

    class:      "tm",
    data_theme: theme,
    inner: [
        // (finished HTML, not a text: the styles need no escaping, and escaping a long
        // text is slow in the evaluator)
        Style: { inner: {
            content_type: "text/html",
            html:         (join: { parts: tm_style, by: "\n" }).text,
        } },
        Header: {
            class: "tm-head",
            inner: [H1: { class: "tm-h1", inner: "todos" }, theme_switch],
        },
        {
            ..Card,
            more_classes: ["tm-card"],
            content: [
                entry,
                ..match todos.values.len {
                    0 => [P: {
                        key:   "empty",
                        class: "tm-empty",
                        inner: "Nothing to do yet.",
                    }],
                    _ => [
                        rows,
                        Div: {
                            key:   "foot",
                            class: "tm-foot",
                            inner: [counter, filters, clear],
                        },
                    ],
                },
            ],
        },
        P: { class: "tm-info", inner: "Double-click a todo to edit it." },
    ],
};

//! ## The page
//!
//! The list is a thing (it has an id of its own), and the page shows it. Click it: each
//! click goes to the nearest thing around the element that takes it, that thing takes its
//! next step, and the page is sent what changed.

todomvc: Todos: { id };

page: BrowserPage: { id, inner: todomvc };
"###;

use graph_html::patch::{Escaped, Step as At, Value};
use graph_html::{BrowserApp, BrowserEvent, Click, Connected, DblClick, ElementCommand, FocusOut, KeyDown, Listen, Step, Submit};

/// Where the page goes in the place it is shown in.
const PAGE: [At; 1] = [At::Place(0)];
/// The page at the start, as the browser is sent it.
const FIRST_PAGE: &str = "<div class=\"tm\" data-theme=\"light\" data-at=\"todomvc\"><style>body { margin: 0; }\n.tm { background: var(--color-base-200); color: var(--color-base-content); \n  min-height: 100%; padding: 1.5rem 1rem 2rem; font-family: ui-sans-serif, system-ui, sans-serif; }\n.tm-head { max-width: 36rem; margin: 0 auto 1rem; display: flex; align-items: center; justify-content: space-between; }\n.tm-h1 { font-size: 3rem; font-weight: 200; letter-spacing: .05em; color: var(--color-primary); margin: 0; line-height: 1; }\n.tm-theme { display: flex; gap: .4rem; align-items: center; cursor: pointer; opacity: .8; }\n.tm-card { max-width: 36rem; margin: 0 auto; }\n.tm-card .card-body { gap: .75rem; padding: 1rem; }\n.tm-all { font-weight: 700; }\n.tm-entry { display: flex; width: 100%; }\n.tm-new { min-width: 0; flex: 1; }\n.tm-edit-box { width: 100%; }\n.tm-row { align-items: center; padding: .5rem .25rem; }\n.tm-title { overflow-wrap: anywhere; cursor: text; user-select: none; padding: .25rem 0; }\n.tm-done .tm-title { text-decoration: line-through; opacity: .5; }\n.tm-destroy { opacity: .35; }\n.tm-row:hover .tm-destroy, .tm-destroy:focus { opacity: 1; }\n.tm-foot { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; justify-content: space-between; \n  border-top: 1px solid var(--color-base-300); padding-top: .75rem; }\n.tm-empty { opacity: .6; text-align: center; padding: .5rem; margin: 0; }\n.tm-info { text-align: center; font-size: .8rem; opacity: .6; margin: 1rem 0 0; }\n@media (max-width: 30rem) { .tm-foot { justify-content: center; } .tm-h1 { font-size: 2.25rem; } }</style><header class=\"tm-head\"><h1 class=\"tm-h1\">todos</h1><label class=\"tm-theme\"><span>☀</span><input data-key=\"theme\" aria-label=\"Dark theme\" class=\"toggle toggle-sm\" data-at=\"todomvc.theme_box\" type=\"checkbox\"><span>☾</span></label></header><div class=\"card bg-base-100 shadow-sm tm-card\"><div class=\"card-body\"><form data-key=\"new\" class=\"join tm-entry\"><input aria-label=\"New todo\" autocomplete=\"off\" autofocus class=\"input join-item tm-new\" name=\"title\" placeholder=\"What needs to be done?\"><button class=\"btn btn-primary join-item\">Add</button></form><p data-key=\"empty\" class=\"tm-empty\">Nothing to do yet.</p></div></div><p class=\"tm-info\">Double-click a todo to edit it.</p></div>";
/// `tm_style`, joined: the page's own styles.
const TM_STYLE: &str = "body { margin: 0; }\n.tm { background: var(--color-base-200); color: var(--color-base-content); \n  min-height: 100%; padding: 1.5rem 1rem 2rem; font-family: ui-sans-serif, system-ui, sans-serif; }\n.tm-head { max-width: 36rem; margin: 0 auto 1rem; display: flex; align-items: center; justify-content: space-between; }\n.tm-h1 { font-size: 3rem; font-weight: 200; letter-spacing: .05em; color: var(--color-primary); margin: 0; line-height: 1; }\n.tm-theme { display: flex; gap: .4rem; align-items: center; cursor: pointer; opacity: .8; }\n.tm-card { max-width: 36rem; margin: 0 auto; }\n.tm-card .card-body { gap: .75rem; padding: 1rem; }\n.tm-all { font-weight: 700; }\n.tm-entry { display: flex; width: 100%; }\n.tm-new { min-width: 0; flex: 1; }\n.tm-edit-box { width: 100%; }\n.tm-row { align-items: center; padding: .5rem .25rem; }\n.tm-title { overflow-wrap: anywhere; cursor: text; user-select: none; padding: .25rem 0; }\n.tm-done .tm-title { text-decoration: line-through; opacity: .5; }\n.tm-destroy { opacity: .35; }\n.tm-row:hover .tm-destroy, .tm-destroy:focus { opacity: 1; }\n.tm-foot { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; justify-content: space-between; \n  border-top: 1px solid var(--color-base-300); padding-top: .75rem; }\n.tm-empty { opacity: .6; text-align: center; padding: .5rem; margin: 0; }\n.tm-info { text-align: center; font-size: .8rem; opacity: .6; margin: 1rem 0 0; }\n@media (max-width: 30rem) { .tm-foot { justify-content: center; } .tm-h1 { font-size: 2.25rem; } }";
/// What the card shows when there is no todo.
const EMPTY: &str = "<p data-key=\"empty\" class=\"tm-empty\">Nothing to do yet.</p>";
/// What the foot shows when no todo is done.
const SPACER: &str = "<span data-key=\"spacer\" class=\"tm-spacer\"></span>";

// The steps of the paths the browser reports an event at (`LISTEN`).
const TODOMVC: Step = Step::Name("todomvc");
const ADDED: Step = Step::Name("added");
const DONE_BOX: Step = Step::Name("done_box");
const WORDS_SHOWN: Step = Step::Name("words_shown");
const DESTROY: Step = Step::Name("destroy");
const EDIT_BOX: Step = Step::Name("edit_box");
const EDIT_FORM: Step = Step::Name("edit_form");
const TOGGLE_ALL: Step = Step::Name("toggle_all");
const ALL_TAB: Step = Step::Name("all_tab");
const ACTIVE_TAB: Step = Step::Name("active_tab");
const COMPLETED_TAB: Step = Step::Name("completed_tab");
const CLEAR_COMPLETED: Step = Step::Name("clear_completed");
const THEME_BOX: Step = Step::Name("theme_box");
const CONNECTED: Step = Step::Name("connected");

/// `Filter: in ["all", "active", "completed"]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    All,
    Active,
    Completed,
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

/// `Toggle | Mark | StartEdit | SaveEdit | EditKey | Destroy`: what a `Todo` takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TodoEvent {
    Toggle,
    Mark(Mark),
    StartEdit,
    SaveEdit(SaveEdit),
    EditKey(EditKey),
    Destroy,
}

/// `Submit | ShowOnly`: what `Todos` takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TodosEvent {
    Submit(Submit),
    ShowOnly(ShowOnly),
}

/// `KeyDown | FocusOut`: what a todo's edit box takes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TodomvcAddedEditBoxEvent {
    KeyDown(KeyDown),
    FocusOut(FocusOut),
}

/// `MarkAll | ClearCompleted`: what `every_todo` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EveryTodoEvent {
    MarkAll(MarkAll),
    ClearCompleted,
}

/// An event handed in, by the path of what takes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `todomvc`.
    Todomvc(TodosEvent),
    /// Into `todomvc → added → k`: the todo keyed `k`.
    TodomvcAdded(u64, TodoEvent),
    /// Into its box, its words, its delete button, its edit box and its edit form.
    TodomvcAddedDoneBox(u64, Click),
    TodomvcAddedWordsShown(u64, DblClick),
    TodomvcAddedDestroy(u64, Click),
    TodomvcAddedEditBox(u64, TodomvcAddedEditBoxEvent),
    TodomvcAddedEditForm(u64, Submit),
    /// Into the list's elements that take clicks.
    TodomvcToggleAll(Click),
    TodomvcAllTab(Click),
    TodomvcActiveTab(Click),
    TodomvcCompletedTab(Click),
    TodomvcClearCompleted(Click),
    TodomvcThemeBox(Click),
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
    /// The newest words saved, trimmed (the words it was added with, at first).
    pub words: String,
    pub editing: bool,
}

/// The program running.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    todomvc_filter: Filter,
    /// `todomvc.theme` is `"dark"`: an odd number of clicks on the theme box.
    todomvc_theme: bool,
    /// How many events `todomvc` has taken: the key of the next todo.
    todomvc_heard: u64,
    /// `todomvc.added`, less the todos deleted.
    todomvc_added: BTreeMap<u64, Todo>,
}

/// What the card's body is worked out from, as it was before an event that can change it.
struct InnerWas {
    todomvc_added: BTreeMap<u64, Todo>,
    todomvc_filter: Filter,
}

/// `todomvc.left` of these todos: those not done.
fn left_of(todos: &BTreeMap<u64, Todo>) -> usize {
    todos.values().filter(|row| !row.done).count()
}

/// Whether the filter shows a todo (`visible`'s test).
const fn visible(todomvc_filter: Filter, row: &Todo) -> bool {
    match todomvc_filter {
        Filter::Active => !row.done,
        Filter::Completed => row.done,
        Filter::All => true,
    }
}

const fn todo_class(row: &Todo) -> &'static str {
    if row.editing {
        "list-row tm-row tm-editing"
    } else if row.done {
        "list-row tm-row tm-done"
    } else {
        "list-row tm-row"
    }
}

const fn toggle_all_class(left: usize) -> &'static str {
    if left == 0 { "btn join-item tm-all btn-success" } else { "btn join-item tm-all" }
}

const fn tab_class(open: bool) -> &'static str {
    if open { "tab tab-active" } else { "tab" }
}

/// The filters' tabs: each one's key, its words, and the filter it shows.
const TABS: [(&str, &str, Filter); 3] = [("all", "All", Filter::All), ("active", "Active", Filter::Active), ("completed", "Completed", Filter::Completed)];

/// A step to the node known by `key`.
fn key(key: impl ToString) -> At {
    At::Key(key.to_string())
}

/// A todo's words being edited.
fn edit_html(k: u64, row: &Todo) -> String {
    format!(
        "<form data-key=\"edit\" class=\"list-col-grow\" data-at=\"todomvc.added.{k}.edit_form\"><input data-key=\"box\" aria-label=\"Edit the todo\" autocomplete=\"off\" autofocus class=\"input input-primary tm-edit-box\" data-at=\"todomvc.added.{k}.edit_box\" name=\"title\" value=\"{}\"></form>",
        Escaped(&row.words)
    )
}

/// A todo's box to tick.
fn done_html(k: u64, row: &Todo) -> String {
    let checked = if row.done { " checked" } else { "" };
    format!("<input data-key=\"done\" aria-label=\"Done\"{checked} class=\"checkbox\" data-at=\"todomvc.added.{k}.done_box\" type=\"checkbox\">")
}

/// A todo's words.
fn title_html(k: u64, row: &Todo) -> String {
    format!(
        "<span data-key=\"title\" class=\"list-col-grow tm-title\" data-at=\"todomvc.added.{k}.words_shown\" title=\"Double-click to edit\">{}</span>",
        Escaped(&row.words)
    )
}

/// A todo's button that deletes it.
fn destroy_html(k: u64) -> String {
    format!("<button data-key=\"destroy\" aria-label=\"Delete\" class=\"btn btn-ghost btn-sm btn-square tm-destroy\" data-at=\"todomvc.added.{k}.destroy\">✕</button>")
}

/// A todo as the browser is sent it: known by its key, its elements by their paths.
fn todo_html(k: u64, row: &Todo) -> String {
    let inside = if row.editing { edit_html(k, row) } else { format!("{}{}{}", done_html(k, row), title_html(k, row), destroy_html(k)) };
    format!("<li data-key=\"{k}\" class=\"{}\" data-at=\"todomvc.added.{k}\">{inside}</li>", todo_class(row))
}

impl App {
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { todomvc_filter: Filter::All, todomvc_theme: false, todomvc_heard: 0, todomvc_added: BTreeMap::new() }
    }

    /// Sends what the program sends before any event: the page.
    pub fn start(&mut self, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        browser(&[], ElementCommand::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.to_string() });
    }

    /// Hands in one event and handles what it causes. An element's event is the kind of the
    /// program's own it sends the value around it that takes it.
    pub fn handle(&mut self, e: In, browser: &mut impl FnMut(&[Step], ElementCommand), _out: &mut impl Outputs) {
        let saved = |value: String| TodoEvent::SaveEdit(SaveEdit { value });
        match e {
            In::Todomvc(e) => self.todos(e, browser),
            In::TodomvcAllTab(_) => self.todos(TodosEvent::ShowOnly(ShowOnly { filter: Filter::All }), browser),
            In::TodomvcActiveTab(_) => self.todos(TodosEvent::ShowOnly(ShowOnly { filter: Filter::Active }), browser),
            In::TodomvcCompletedTab(_) => self.todos(TodosEvent::ShowOnly(ShowOnly { filter: Filter::Completed }), browser),
            In::TodomvcAdded(k, e) => self.todo(k, e, browser),
            In::TodomvcAddedDoneBox(k, _) => self.todo(k, TodoEvent::Toggle, browser),
            In::TodomvcAddedWordsShown(k, _) => self.todo(k, TodoEvent::StartEdit, browser),
            In::TodomvcAddedDestroy(k, _) => self.todo(k, TodoEvent::Destroy, browser),
            In::TodomvcAddedEditBox(k, TodomvcAddedEditBoxEvent::KeyDown(e)) => self.todo(k, TodoEvent::EditKey(EditKey { value: e.key }), browser),
            In::TodomvcAddedEditBox(k, TodomvcAddedEditBoxEvent::FocusOut(e)) => self.todo(k, saved(e.target.value), browser),
            In::TodomvcAddedEditForm(k, e) => self.todo(k, saved(e.target.value), browser),
            In::EveryTodo(e) => self.every_todo(e, browser),
            In::TodomvcToggleAll(_) => {
                let done = left_of(&self.todomvc_added) > 0;
                self.every_todo(EveryTodoEvent::MarkAll(MarkAll { done }), browser);
            }
            In::TodomvcClearCompleted(_) => self.every_todo(EveryTodoEvent::ClearCompleted, browser),
            In::TodomvcThemeBox(_) => {
                // (two attributes of their own, sent with no comparison: they flip with each click)
                self.todomvc_theme = !self.todomvc_theme;
                let theme = if self.todomvc_theme { "dark" } else { "light" };
                browser(&[], ElementCommand::AttributeChange { at: vec![key("todomvc")], name: "data-theme".into(), value: Value::Text(theme.into()) });
                let checked = if self.todomvc_theme { Value::On } else { Value::Off };
                browser(&[], ElementCommand::AttributeChange { at: vec![key("todomvc"), At::Place(1), At::Place(1), key("theme")], name: "checked".into(), value: checked });
            }
            In::Connected(_) => browser(&[], ElementCommand::Insertion { at: PAGE.to_vec(), html: self.page_html() }),
        }
    }

    /// The list takes an event: a todo typed, or a filter.
    fn todos(&mut self, e: TodosEvent, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let was = self.inner_was();
        match e {
            TodosEvent::Submit(n) => {
                let words = n.target.value.trim();
                if !words.is_empty() {
                    self.todomvc_added.insert(self.todomvc_heard, Todo { done: false, words: words.to_string(), editing: false });
                }
            }
            TodosEvent::ShowOnly(show) => self.todomvc_filter = show.filter,
        }
        self.todomvc_heard += 1;
        self.inner_changes(&was, browser);
    }

    /// The todo keyed `k` takes an event (a todo deleted takes none).
    fn todo(&mut self, k: u64, e: TodoEvent, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let was = self.inner_was();
        let Some(row) = self.todomvc_added.get_mut(&k) else { return };
        match e {
            TodoEvent::Toggle => row.done = !row.done,
            TodoEvent::Mark(m) => row.done = m.done,
            TodoEvent::StartEdit => row.editing = true,
            TodoEvent::SaveEdit(saved) => {
                let words = saved.value.trim();
                if words.is_empty() {
                    self.todomvc_added.remove(&k);
                } else {
                    row.words = words.to_string();
                    row.editing = false;
                }
            }
            TodoEvent::EditKey(e) => {
                if e.value == "Escape" {
                    row.editing = false;
                }
            }
            TodoEvent::Destroy => {
                self.todomvc_added.remove(&k);
            }
        }
        self.inner_changes(&was, browser);
    }

    /// Every todo takes the event: one walk of the map.
    fn every_todo(&mut self, e: EveryTodoEvent, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let was = self.inner_was();
        match e {
            EveryTodoEvent::MarkAll(e) => {
                for row in self.todomvc_added.values_mut() {
                    row.done = e.done;
                }
            }
            EveryTodoEvent::ClearCompleted => self.todomvc_added.retain(|_, row| !row.done),
        }
        self.inner_changes(&was, browser);
    }

    /// What the card's body is worked out from, as it is now.
    fn inner_was(&self) -> InnerWas {
        InnerWas { todomvc_added: self.todomvc_added.clone(), todomvc_filter: self.todomvc_filter }
    }

    /// The commands that change the card's body from what it was (`was`) to what it is now,
    /// in `Diff`'s order: the nodes whose key is gone first, then each node wanted, changed
    /// where it is or put in at its place.
    fn inner_changes(&self, was: &InnerWas, browser: &mut impl FnMut(&[Step], ElementCommand)) {
        let at = |steps: &[At]| [&[key("todomvc"), At::Place(2), At::Place(0)][..], steps].concat();
        let mut send = |c: ElementCommand| browser(&[], c);
        let (was_left, left) = (left_of(&was.todomvc_added), left_of(&self.todomvc_added));
        let was_completed = was.todomvc_added.len() - was_left;
        let completed = self.todomvc_added.len() - left;
        let (was_empty, empty) = (was.todomvc_added.is_empty(), self.todomvc_added.is_empty());
        let (was_spacer, spacer) = (was_completed == 0, completed == 0);
        if was_empty && !empty {
            send(ElementCommand::Removal { at: at(&[key("empty")]) });
        }
        if empty && !was_empty {
            for name in ["todo-list", "foot", "new"] {
                let at = if name == "new" { at(&[key("new"), key("toggle-all")]) } else { at(&[key(name)]) };
                send(ElementCommand::Removal { at });
            }
            send(ElementCommand::Insertion { at: at(&[At::Place(1)]), html: EMPTY.to_string() });
            return;
        }
        if empty {
            return;
        }
        if was_empty {
            send(ElementCommand::Insertion { at: at(&[key("new"), At::Place(0)]), html: self.toggle_all_html() });
            send(ElementCommand::Insertion { at: at(&[At::Place(1)]), html: self.todo_list_html() });
            send(ElementCommand::Insertion { at: at(&[At::Place(2)]), html: self.foot_html() });
            return;
        }
        if (left == 0) != (was_left == 0) {
            send(ElementCommand::AttributeChange { at: at(&[key("new"), key("toggle-all")]), name: "class".into(), value: Value::Text(toggle_all_class(left).into()) });
        }
        // the rows, by key: those no longer shown leave, then each shown is changed or put in
        for (&k, was_row) in &was.todomvc_added {
            if visible(was.todomvc_filter, was_row) && !self.todomvc_added.get(&k).is_some_and(|row| visible(self.todomvc_filter, row)) {
                send(ElementCommand::Removal { at: at(&[key("todo-list"), key(k)]) });
            }
        }
        let shown = self.todomvc_added.iter().filter(|(_, row)| visible(self.todomvc_filter, row));
        for (n, (&k, row)) in shown.enumerate() {
            let Some(was_row) = was.todomvc_added.get(&k).filter(|was_row| visible(was.todomvc_filter, was_row)) else {
                send(ElementCommand::Insertion { at: at(&[key("todo-list"), At::Place(n as u32)]), html: todo_html(k, row) });
                continue;
            };
            let at = |steps: &[At]| at(&[&[key("todo-list"), key(k)][..], steps].concat());
            if todo_class(row) != todo_class(was_row) {
                send(ElementCommand::AttributeChange { at: at(&[]), name: "class".into(), value: Value::Text(todo_class(row).into()) });
            }
            match (was_row.editing, row.editing) {
                (false, true) => {
                    for name in ["done", "title", "destroy"] {
                        send(ElementCommand::Removal { at: at(&[key(name)]) });
                    }
                    send(ElementCommand::Insertion { at: at(&[At::Place(0)]), html: edit_html(k, row) });
                }
                (true, false) => {
                    send(ElementCommand::Removal { at: at(&[key("edit")]) });
                    let parts = [done_html(k, row), title_html(k, row), destroy_html(k)];
                    for (place, html) in parts.into_iter().enumerate() {
                        send(ElementCommand::Insertion { at: at(&[At::Place(place as u32)]), html });
                    }
                }
                (true, true) => {
                    if row.words != was_row.words {
                        send(ElementCommand::AttributeChange { at: at(&[key("edit"), key("box")]), name: "value".into(), value: Value::Text(row.words.clone()) });
                    }
                }
                (false, false) => {
                    if row.done != was_row.done {
                        send(ElementCommand::AttributeChange { at: at(&[key("done")]), name: "checked".into(), value: if row.done { Value::On } else { Value::Off } });
                    }
                    if row.words != was_row.words {
                        send(ElementCommand::TextChange { at: at(&[key("title"), At::Place(0)]), text: row.words.clone() });
                    }
                }
            }
        }
        // the foot: "clear completed" or the spacer, the count, the tabs
        if was_spacer && !spacer {
            send(ElementCommand::Removal { at: at(&[key("foot"), key("spacer")]) });
        }
        if spacer && !was_spacer {
            send(ElementCommand::Removal { at: at(&[key("foot"), key("clear")]) });
        }
        if left != was_left {
            send(ElementCommand::TextChange { at: at(&[key("foot"), key("todo-count"), At::Place(0)]), text: count_text(left) });
        }
        for (name, _, filter) in TABS {
            let open = self.todomvc_filter == filter;
            if open != (was.todomvc_filter == filter) {
                send(ElementCommand::AttributeChange { at: at(&[key("foot"), key("filters"), key(name)]), name: "class".into(), value: Value::Text(tab_class(open).into()) });
            }
        }
        if spacer != was_spacer {
            send(ElementCommand::Insertion { at: at(&[key("foot"), At::Place(2)]), html: self.clear_html() });
        } else if !spacer && completed != was_completed {
            send(ElementCommand::TextChange { at: at(&[key("foot"), key("clear"), At::Place(0)]), text: format!("Clear completed ({completed})") });
        }
    }

    /// "Toggle all", as the browser is sent it.
    fn toggle_all_html(&self) -> String {
        let class = toggle_all_class(left_of(&self.todomvc_added));
        format!("<button data-key=\"toggle-all\" aria-label=\"Mark all as complete\" class=\"{class}\" data-at=\"todomvc.toggle_all\" title=\"Mark all as complete\" type=\"button\">✓</button>")
    }

    /// "Clear completed", or the spacer in its place when no todo is done.
    fn clear_html(&self) -> String {
        match self.todomvc_added.len() - left_of(&self.todomvc_added) {
            0 => SPACER.to_string(),
            n => format!("<button data-key=\"clear\" class=\"btn btn-ghost btn-sm\" data-at=\"todomvc.clear_completed\">Clear completed ({n})</button>"),
        }
    }

    /// The todos the filter shows, in a `ul`.
    fn todo_list_html(&self) -> String {
        let rows: String = self.todomvc_added.iter().filter(|(_, row)| visible(self.todomvc_filter, row)).map(|(&k, row)| todo_html(k, row)).collect();
        format!("<ul class=\"list\" id=\"todo-list\">{rows}</ul>")
    }

    /// The foot: the count, the tabs, and "clear completed".
    fn foot_html(&self) -> String {
        let tabs: String = TABS
            .iter()
            .map(|(name, words, filter)| {
                let class = tab_class(self.todomvc_filter == *filter);
                format!("<button data-key=\"{name}\" class=\"{class}\" data-at=\"todomvc.{name}_tab\" role=\"tab\" type=\"button\">{words}</button>")
            })
            .collect();
        format!(
            "<div data-key=\"foot\" class=\"tm-foot\"><span class=\"badge badge-primary badge-soft\" id=\"todo-count\">{}</span><div data-key=\"filters\" class=\"tabs tabs-box tabs-sm\" role=\"tablist\">{tabs}</div>{}</div>",
            count_text(left_of(&self.todomvc_added)),
            self.clear_html()
        )
    }

    /// The page as it is now, as a browser that connects is sent it.
    fn page_html(&self) -> String {
        let theme = if self.todomvc_theme { "dark" } else { "light" };
        let checked = if self.todomvc_theme { " checked" } else { "" };
        let (toggle_all, body) = match self.todomvc_added.is_empty() {
            true => (String::new(), EMPTY.to_string()),
            false => (self.toggle_all_html(), format!("{}{}", self.todo_list_html(), self.foot_html())),
        };
        format!(
            "<div class=\"tm\" data-theme=\"{theme}\" data-at=\"todomvc\"><style>{TM_STYLE}</style><header class=\"tm-head\"><h1 class=\"tm-h1\">todos</h1><label class=\"tm-theme\"><span>☀</span><input data-key=\"theme\" aria-label=\"Dark theme\"{checked} class=\"toggle toggle-sm\" data-at=\"todomvc.theme_box\" type=\"checkbox\"><span>☾</span></label></header><div class=\"card bg-base-100 shadow-sm tm-card\"><div class=\"card-body\"><form data-key=\"new\" class=\"join tm-entry\">{toggle_all}<input aria-label=\"New todo\" autocomplete=\"off\" autofocus class=\"input join-item tm-new\" name=\"title\" placeholder=\"What needs to be done?\"><button class=\"btn btn-primary join-item\">Add</button></form>{body}</div></div><p class=\"tm-info\">Double-click a todo to edit it.</p></div>"
        )
    }
}

/// What the counter says.
fn count_text(left: usize) -> String {
    format!("{left} {} left", if left == 1 { "item" } else { "items" })
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl<O: Outputs> BrowserApp<O> for App {
    /// What the browser listens for, at each element that takes events.
    const LISTEN: &'static [Listen] = &[
        Listen { at: &[Some(TODOMVC)], kind: "Submit", only: &[], fields: &["target.value"] },
        Listen { at: &[Some(TODOMVC), Some(ADDED), None, Some(DONE_BOX)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(ADDED), None, Some(WORDS_SHOWN)], kind: "DblClick", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(ADDED), None, Some(DESTROY)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(ADDED), None, Some(EDIT_BOX)], kind: "KeyDown", only: &[], fields: &["key"] },
        Listen { at: &[Some(TODOMVC), Some(ADDED), None, Some(EDIT_BOX)], kind: "FocusOut", only: &[], fields: &["target.value"] },
        Listen { at: &[Some(TODOMVC), Some(ADDED), None, Some(EDIT_FORM)], kind: "Submit", only: &[], fields: &["target.value"] },
        Listen { at: &[Some(TODOMVC), Some(TOGGLE_ALL)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(ALL_TAB)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(ACTIVE_TAB)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(COMPLETED_TAB)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(CLEAR_COMPLETED)], kind: "Click", only: &[], fields: &[] },
        Listen { at: &[Some(TODOMVC), Some(THEME_BOX)], kind: "Click", only: &[], fields: &[] },
    ];

    fn start(&mut self, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        App::start(self, commands, out);
    }

    /// An event the browser reports at `at`, as what takes it.
    fn browser(&mut self, at: &[Step], event: BrowserEvent, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {
        use BrowserEvent as B;
        let e = match (at, event) {
            ([CONNECTED], B::Connected(c)) => In::Connected(c),
            ([TODOMVC], B::Submit(e)) => In::Todomvc(TodosEvent::Submit(e)),
            ([TODOMVC, ADDED, Step::Key(k), DONE_BOX], B::Click(e)) => In::TodomvcAddedDoneBox(*k, e),
            ([TODOMVC, ADDED, Step::Key(k), WORDS_SHOWN], B::DblClick(e)) => In::TodomvcAddedWordsShown(*k, e),
            ([TODOMVC, ADDED, Step::Key(k), DESTROY], B::Click(e)) => In::TodomvcAddedDestroy(*k, e),
            ([TODOMVC, ADDED, Step::Key(k), EDIT_BOX], B::KeyDown(e)) => In::TodomvcAddedEditBox(*k, TodomvcAddedEditBoxEvent::KeyDown(e)),
            ([TODOMVC, ADDED, Step::Key(k), EDIT_BOX], B::FocusOut(e)) => In::TodomvcAddedEditBox(*k, TodomvcAddedEditBoxEvent::FocusOut(e)),
            ([TODOMVC, ADDED, Step::Key(k), EDIT_FORM], B::Submit(e)) => In::TodomvcAddedEditForm(*k, e),
            ([TODOMVC, TOGGLE_ALL], B::Click(e)) => In::TodomvcToggleAll(e),
            ([TODOMVC, ALL_TAB], B::Click(e)) => In::TodomvcAllTab(e),
            ([TODOMVC, ACTIVE_TAB], B::Click(e)) => In::TodomvcActiveTab(e),
            ([TODOMVC, COMPLETED_TAB], B::Click(e)) => In::TodomvcCompletedTab(e),
            ([TODOMVC, CLEAR_COMPLETED], B::Click(e)) => In::TodomvcClearCompleted(e),
            ([TODOMVC, THEME_BOX], B::Click(e)) => In::TodomvcThemeBox(e),
            _ => return,
        };
        self.handle(e, commands, out);
    }
}

// ---- the scenarios

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_html::patch::Command;
    use graph_html::Target;

    /// The commands one event sends.
    fn sent(app: &mut App, e: In) -> Vec<Command> {
        let mut cs = Vec::new();
        app.handle(e, &mut |to: &[Step], c| {
            assert!(to.is_empty());
            cs.push(c);
        }, &mut ());
        cs
    }

    fn typed(words: &str) -> Submit {
        Submit { target: Target { value: words.into(), checked: false }, time_ms: 0 }
    }

    fn click() -> Click {
        Click { target: Target::default(), time_ms: 0 }
    }

    /// The page at the start is the page as it is before any event, and a connecting browser
    /// is sent the page as it is now.
    #[test]
    fn the_first_page_is_the_page_now() {
        let mut app = App::new();
        assert_eq!(app.page_html(), FIRST_PAGE);
        let mut first = Vec::new();
        app.start(&mut |_: &[Step], c| first.push(c), &mut ());
        assert_eq!(first, [Command::Insertion { at: PAGE.to_vec(), html: FIRST_PAGE.into() }]);
        sent(&mut app, In::Todomvc(TodosEvent::Submit(typed("a"))));
        let cs = sent(&mut app, In::Connected(Connected {}));
        assert_eq!(cs, [Command::Insertion { at: PAGE.to_vec(), html: app.page_html() }]);
    }

    /// A todo added, ticked by its box, edited and deleted: the page follows.
    #[test]
    fn the_list_and_its_page() {
        let mut app = App::new();
        // empty words add nothing, but are heard
        assert!(sent(&mut app, In::Todomvc(TodosEvent::Submit(typed("   ")))).is_empty());
        // the first todo: the words for none go, "toggle all", the list and the foot come
        let cs = sent(&mut app, In::Todomvc(TodosEvent::Submit(typed("  Buy milk "))));
        assert_eq!(cs.len(), 4);
        assert_eq!(app.todomvc_added[&1].words, "Buy milk");
        // ticked by its box: its class, its box, the count, "clear completed"
        let cs = sent(&mut app, In::TodomvcAddedDoneBox(1, click()));
        assert!(app.todomvc_added[&1].done);
        assert!(cs.iter().any(|c| matches!(c, Command::AttributeChange { name, .. } if name == "checked")));
        // double-clicked, then saved empty: deleted, and the words for none come back
        sent(&mut app, In::TodomvcAddedWordsShown(1, DblClick { target: Target::default(), time_ms: 0 }));
        assert!(app.todomvc_added[&1].editing);
        sent(&mut app, In::TodomvcAddedEditForm(1, typed("  ")));
        assert!(app.todomvc_added.is_empty());
        assert_eq!(app.page_html(), FIRST_PAGE);
    }
}
