//! Target: TodoMVC's model without its page (`crates/graph-web/examples/todomvc.graph`, the
//! list and what is worked out from it; the page's elements left out). Hand-written first;
//! the generator is to be changed to match.
//!
//! - **The `Machine`'s state is one `Vec<Todo>`, stepped in place.** Each arm builds the
//!   todos after an event from the todos before it; in Rust that is the change itself: an
//!   `Add` pushes, `Toggle` flips the matching todos' `done`, `Destroy` and `ClearCompleted`
//!   `retain`, `SaveEdit` renames or removes. Nothing is copied: a `{ ..one, done: … }` of a
//!   todo that the arm keeps whole is that todo, left where it is.
//! - **`steps.len - 1` is a counter** of the steps taken (the kinds in `on`), not a list of
//!   them: a todo's `number` is the counter after its step. (At `i32::MAX` steps a new
//!   todo's number would be no `Int32`: the program would have no value. Two thousand million
//!   events are not handed to a page; the counter is not tested for it.)
//! - **What is read of the newest events is kept as its value** (rule 11): `filter` a
//!   `Filter` set by each `ShowOnly` (starting at `"all"`, the `??`'s), `edited` an
//!   `Option<i32>` set by `StartEdit` and cleared by `SaveEdit` and by `EditKey` of
//!   `"Escape"` (`Nobody` is `None`), the theme one `bool` flipped by each `SwitchTheme`
//!   (rule 14). The events themselves are not kept.
//! - **`Filter: in ["all", "active", "completed"]` is an `enum`**, a closed choice of three
//!   texts, written as its text where it is shown.
//! - `left`, `completed` and `shown` are worked out when read; `ToggleAll` reads `before.left`
//!   before it changes anything.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Todo:   { number: Int32, title: Str, done: Bool };
Filter: in ["all", "active", "completed"];
Nobody: id;

NewTodo:        { id, value: Str };
Toggle:         { id, which: Int32 };
ToggleAll:      { id };
StartEdit:      { id, which: Int32 };
SaveEdit:       { id, which: Int32, value: Str };
EditKey:        { id, which: Int32, value: Str };
Destroy:        { id, which: Int32 };
ShowOnly:       { id, filter: Filter };
ClearCompleted: { id };
SwitchTheme:    { id };

TodoMvc: Machine: {
    on: [NewTodo, Toggle, ToggleAll, SaveEdit, Destroy, ClearCompleted],
    { todos: [Todo; _] }: match event {
        Init => { todos: [] },
        typed: NewTodo => match typed.value.trim {
            "" => before,
            words => { todos: [
                ..before.todos,
                { number: steps.len - 1, title: words, done: false },
            ] },
        },
        tick: Toggle => { todos: [
            match one.number == tick.which {
                true  => { ..one, done: not one.done },
                false => one,
            }
            for one in before.todos
        ] },
        _: ToggleAll => { todos: [
            { ..one, done: before.left > 0 }
            for one in before.todos
        ] },
        save: SaveEdit => { todos: match save.value.trim {
            "" => [one for one: .number != save.which in before.todos],
            words => [
                match one.number == save.which {
                    true  => { ..one, title: words },
                    false => one,
                }
                for one in before.todos
            ],
        } },
        gone: Destroy => { todos: [one for one: .number != gone.which in before.todos] },
        _: ClearCompleted => { todos: [one for one: { done: false } in before.todos] },
    },

    filter: [show.filter for show: ShowOnly in events_in][-1] ?? "all",
    edited: match [
        e
        for e: StartEdit | SaveEdit | (EditKey: { value: "Escape" }) in events_in
    ][-1] { edit: StartEdit => edit.which, _ => Nobody },
    theme: match [flip for flip: SwitchTheme in events_in].len % 2 {
        0 => "light",
        _ => "dark",
    },

    left:      [1 for { done: false } in todos].len,
    completed: todos.len - left,
    shown: match filter {
        "active"    => [one for one: { done: false } in todos],
        "completed" => [one for one: { done: true } in todos],
        _           => todos,
    },
};
todomvc: TodoMvc: Receiver: { id };
"#;

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Todomvc,
    /// A channel: nothing here listens to one.
    Topic(String),
}

/// `Filter: in ["all", "active", "completed"]`: which todos are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    All,
    Active,
    Completed,
}

impl Filter {
    /// The text it is.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Filter::All => "all",
            Filter::Active => "active",
            Filter::Completed => "completed",
        }
    }
}

/// `Todo: { number: Int32, title: Str, done: Bool }`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Todo {
    pub number: i32,
    pub title: String,
    pub done: bool,
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    NewTodo { to: To, value: String },
    Toggle { to: To, which: i32 },
    ToggleAll { to: To },
    StartEdit { to: To, which: i32 },
    SaveEdit { to: To, which: i32, value: String },
    EditKey { to: To, which: i32, value: String },
    Destroy { to: To, which: i32 },
    ShowOnly { to: To, filter: Filter },
    ClearCompleted { to: To },
    SwitchTheme { to: To },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: the list's state, and what it keeps of its newest events.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct App {
    /// `todomvc.todos`.
    todos: Vec<Todo>,
    /// `todomvc.steps.len - 1`: the steps taken since `Init`.
    step: i32,
    /// `todomvc.filter`.
    filter: Filter,
    /// `todomvc.edited`: the todo being edited, `None` for `Nobody`.
    edited: Option<i32>,
    /// `todomvc.theme` is `"dark"`: an odd number of `SwitchTheme`s.
    dark: bool,
}

impl App {
    /// Hands in `Start`: the list is empty, and nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self { todos: Vec::new(), step: 0, filter: Filter::All, edited: None, dark: false }, Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        match event {
            // the steps of the list
            In::NewTodo { to: To::Todomvc, value } => {
                self.step += 1;
                let words = value.trim();
                if !words.is_empty() {
                    self.todos.push(Todo { number: self.step, title: words.to_string(), done: false });
                }
            }
            In::Toggle { to: To::Todomvc, which } => {
                self.step += 1;
                for one in self.todos.iter_mut().filter(|one| one.number == which) {
                    one.done = !one.done;
                }
            }
            In::ToggleAll { to: To::Todomvc } => {
                self.step += 1;
                let done = self.left() > 0;
                for one in &mut self.todos {
                    one.done = done;
                }
            }
            In::SaveEdit { to: To::Todomvc, which, value } => {
                self.step += 1;
                self.edited = None;
                match value.trim() {
                    "" => self.todos.retain(|one| one.number != which),
                    words => {
                        for one in self.todos.iter_mut().filter(|one| one.number == which) {
                            one.title = words.to_string();
                        }
                    }
                }
            }
            In::Destroy { to: To::Todomvc, which } => {
                self.step += 1;
                self.todos.retain(|one| one.number != which);
            }
            In::ClearCompleted { to: To::Todomvc } => {
                self.step += 1;
                self.todos.retain(|one| !one.done);
            }
            // what is read of the newest events
            In::StartEdit { to: To::Todomvc, which } => self.edited = Some(which),
            In::EditKey { to: To::Todomvc, value, .. } => {
                if value == "Escape" {
                    self.edited = None;
                }
            }
            In::ShowOnly { to: To::Todomvc, filter } => self.filter = filter,
            In::SwitchTheme { to: To::Todomvc } => self.dark = !self.dark,
            // to a channel: heard by nobody
            _ => {}
        }
        Vec::new()
    }

    /// `todomvc.left`: the todos not done.
    fn left(&self) -> usize {
        self.todos.iter().filter(|one| !one.done).count()
    }

    /// `todomvc.completed`.
    fn completed(&self) -> usize {
        self.todos.len() - self.left()
    }

    /// `todomvc.theme`.
    const fn theme(&self) -> &'static str {
        if self.dark { "dark" } else { "light" }
    }

    /// `todomvc.shown`: the todos the filter lets through, in order.
    fn shown(&self) -> impl Iterator<Item = &Todo> {
        let filter = self.filter;
        self.todos.iter().filter(move |one| match filter {
            Filter::All => true,
            Filter::Active => !one.done,
            Filter::Completed => one.done,
        })
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn to_text(to: &To) -> String {
        match to {
            To::Todomvc => "todomvc".into(),
            To::Topic(t) => format!("{t:?}"),
        }
    }

    fn text(e: &In) -> String {
        match e {
            In::NewTodo { to, value } => format!("NewTodo: {{ to: {}, value: {value:?} }}", to_text(to)),
            In::Toggle { to, which } => format!("Toggle: {{ to: {}, which: {which} }}", to_text(to)),
            In::ToggleAll { to } => format!("ToggleAll: {{ to: {} }}", to_text(to)),
            In::StartEdit { to, which } => format!("StartEdit: {{ to: {}, which: {which} }}", to_text(to)),
            In::SaveEdit { to, which, value } => {
                format!("SaveEdit: {{ to: {}, which: {which}, value: {value:?} }}", to_text(to))
            }
            In::EditKey { to, which, value } => {
                format!("EditKey: {{ to: {}, which: {which}, value: {value:?} }}", to_text(to))
            }
            In::Destroy { to, which } => format!("Destroy: {{ to: {}, which: {which} }}", to_text(to)),
            In::ShowOnly { to, filter } => format!("ShowOnly: {{ to: {}, filter: {:?} }}", to_text(to), filter.as_str()),
            In::ClearCompleted { to } => format!("ClearCompleted: {{ to: {} }}", to_text(to)),
            In::SwitchTheme { to } => format!("SwitchTheme: {{ to: {} }}", to_text(to)),
        }
    }

    /// The todos as the language writes them (a struct's fields in the order of their names).
    fn todos<'a>(ts: impl Iterator<Item = &'a Todo>) -> String {
        let shown: Vec<String> = ts
            .map(|t| format!("{{ done: {}, number: {}, title: {:?} }}", t.done, t.number, t.title))
            .collect();
        format!("[{}]", shown.join(", "))
    }

    /// The Rust and the evaluator agree, event by event: nothing is sent, and every value
    /// the list shows is the same.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let t = || To::Todomvc;
        let script = [
            In::NewTodo { to: t(), value: "  Buy milk ".into() },
            In::NewTodo { to: t(), value: "Walk the dog".into() },
            In::NewTodo { to: t(), value: "   ".into() },
            In::Toggle { to: t(), which: 1 },
            In::ShowOnly { to: t(), filter: Filter::Active },
            In::StartEdit { to: t(), which: 2 },
            In::EditKey { to: t(), which: 2, value: "a".into() },
            In::SaveEdit { to: t(), which: 2, value: "Walk the cat".into() },
            In::NewTodo { to: t(), value: "Read".into() },
            In::SwitchTheme { to: t() },
            In::ToggleAll { to: t() },
            In::ShowOnly { to: t(), filter: Filter::Completed },
            In::Toggle { to: t(), which: 6 },
            In::StartEdit { to: t(), which: 6 },
            In::EditKey { to: t(), which: 6, value: "Escape".into() },
            In::ToggleAll { to: t() },
            In::ToggleAll { to: t() },
            In::Toggle { to: t(), which: 6 },
            In::ClearCompleted { to: t() },
            In::SwitchTheme { to: t() },
            In::NewTodo { to: t(), value: "Write".into() },
            In::NewTodo { to: t(), value: "Post".into() },
            In::StartEdit { to: t(), which: 14 },
            In::SaveEdit { to: t(), which: 14, value: "  ".into() },
            In::Toggle { to: t(), which: 99 },
            In::Destroy { to: t(), which: 1 },
            In::ShowOnly { to: t(), filter: Filter::All },
            In::NewTodo { to: To::Topic("all".into()), value: "nobody hears".into() },
            In::SwitchTheme { to: To::Topic("all".into()) },
        ];
        for rust in script {
            let e = text(&rust);
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(&e).unwrap_or_else(|err| panic!("{e}: {err}")).is_empty());
            let mut show = |path: &str| ev.show(path).unwrap_or_else(|err| panic!("{e}: {path}: {err}"));
            assert_eq!(todos(app.todos.iter()), show("todomvc.todos"), "{e}");
            assert_eq!(todos(app.shown()), show("todomvc.shown"), "{e}");
            assert_eq!(format!("{:?}", app.filter.as_str()), show("todomvc.filter"), "{e}");
            assert_eq!(app.edited.map_or("Nobody".to_string(), |n| n.to_string()), show("todomvc.edited"), "{e}");
            assert_eq!(format!("{:?}", app.theme()), show("todomvc.theme"), "{e}");
            assert_eq!(app.left().to_string(), show("todomvc.left"), "{e}");
            assert_eq!(app.completed().to_string(), show("todomvc.completed"), "{e}");
        }
        assert_eq!(todos(app.todos.iter()), r#"[{ done: false, number: 2, title: "Walk the cat" }, { done: false, number: 13, title: "Write" }]"#);
    }
}
