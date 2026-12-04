//! The reactive page (`examples/reactive_page/page.graph`): a component given its database
//! once, with `:`, passed down a tree of views; run from Rust, it recomputes only what reads
//! what changed, and nothing it leaves for run time could have been worked out while
//! compiling.

use graph::graph_std::VecList;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(
        xs.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>(),
    )
}

fn page() -> Page {
    Page::new(PageInputs {
        users: pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
        comments: pairs(&[
            ("u2", "Nice <b>page</b>!"),
            ("u1", "Thanks."),
            ("u9", "Who am I?"),
        ]),
        selected: "u1".into(),
    })
}

#[test]
fn the_page_shows_each_user_by_name() {
    let p = page();
    assert_eq!(
        p.top(),
        "<header>Signed in as <span class=\"user\">Ann</span></header>"
    );
    assert_eq!(
        p.side(),
        "<aside class=\"profile\">Profile: <span class=\"user\">Ann</span></aside>"
    );
    // each comment's author looked up by id; an unknown id is shown as it is; text escaped
    assert_eq!(
        p.talk(),
        "<ul class=\"comments\">\
         <li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>\
         <li><span class=\"user\">Ann</span>Thanks.</li>\
         <li><span class=\"user missing\">u9</span>Who am I?</li></ul>"
    );
    // the whole page is the top element's `html`, each part written once
    assert_eq!(
        p.shown(),
        format!("<main>{}<div class=\"body\">{}{}</div></main>", p.top(), p.side(), p.talk())
    );
    // read back by graph-html, the header is the same tree, written out the same
    let tree = graph_html::patch::parse(p.top());
    assert_eq!(graph_html::patch::Rendered(&tree).to_string(), p.top());
}

/// The four parts as read now, to compare with what they are after a change.
fn parts(p: &Page) -> [String; 4] {
    [p.top().to_string(), p.side().to_string(), p.talk().to_string(), p.shown().to_string()]
}

/// Which of the parts (`top`, `side`, `talk`, `shown`) differ between two readings.
fn differ(before: &[String; 4], now: &[String; 4]) -> [bool; 4] {
    [0, 1, 2, 3].map(|i| before[i] != now[i])
}

#[test]
fn a_change_reaches_only_the_parts_that_show_it() {
    let mut p = page();
    let mut before = parts(&p);
    // a user with no comment and not selected: nothing shown changes
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    let now = parts(&p);
    assert_eq!(differ(&before, &now), [false, false, false, false]);
    before = now;
    // the author of a comment: the comments change, the header does not
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    let now = parts(&p);
    assert_eq!(differ(&before, &now), [false, false, true, true]);
    assert!(p.talk().contains("Bob"));
    before = now;
    // another user selected: the header and the sidebar change, the comments do not
    p.set_selected(String::from("u2"));
    let now = parts(&p);
    assert_eq!(differ(&before, &now), [true, true, false, true]);
    assert!(p.top().contains("Bob"));
}

#[test]
fn rule1_the_users_are_read_as_the_map_the_page_reads() {
    let mut p = page();
    let before = parts(&p);
    // the same users in another order, one given twice: the same map, the same page
    p.set_users(pairs(&[
        ("u3", "Cy"),
        ("u2", "Bo"),
        ("u1", "Ann"),
        ("u2", "Bo"),
    ]));
    assert_eq!(parts(&p), before);
    p.set_users(pairs(&[("u1", "Ann")]));
    assert!(p.talk().contains("user missing\">u2<"));
}

#[test]
fn an_id_given_twice_with_two_names_leaves_nobody_known() {
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Annie")]));
    assert!(p.top().contains("user missing"));
}

/// The page's parts `top`, `side` and `talk` as the evaluator works them out from these
/// users, the comments of `page()` and `u1` selected: each part's `html`, as Rust reads it.
fn evaluated(users: &[(&str, &str)]) -> [String; 3] {
    let list = |xs: &[(&str, &str)]| {
        let xs: Vec<String> = xs.iter().map(|(a, b)| format!("[{a:?}, {b:?}]")).collect();
        format!("[{}]", xs.join(", "))
    };
    let given = format!(
        "{{ users: {}, comments: {}, selected: \"u1\" }}",
        list(users),
        list(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
    );
    let src = format!(
        "include \"examples/reactive_page/page.graph\";\n\
         asked_top: (page: {given}).top.html;\n\
         asked_side: (page: {given}).side.html;\n\
         asked_talk: (page: {given}).talk.html;"
    );
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let p = graph_compiler::Source::text(&src)
                .relative_to(Some(dir))
                .evaluate()
                .unwrap_or_else(|e| panic!("{}", e.message));
            ["asked_top", "asked_side", "asked_talk"].map(|at| {
                let shown = p.show(at).unwrap_or_else(|e| panic!("{at}: {}", e.message));
                // a text is shown quoted, as the program writes it
                let inner = shown.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
                inner.expect("a text").replace("\\\"", "\"").replace("\\\\", "\\")
            })
        })
        .unwrap()
        .join()
        .unwrap()
}

/// Two pairs giving one id two names: the walk in the page's braces is `NotUnique`
/// (OPEN_QUESTIONS 155 (b)), so nobody is known, in the evaluator and in the Rust alike; the
/// Rust keeps neither name. Pairs that repeat one name, and unique ones, agree too.
#[test]
fn the_rust_and_the_evaluator_agree_on_an_id_given_twice() {
    for users in [
        &[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")][..],
        &[("u1", "Ann"), ("u2", "Bo"), ("u1", "Ann")][..],
        &[("u1", "Ann"), ("u2", "Bo"), ("u1", "Annie")][..],
        &[("u2", "Bo"), ("u2", "Bob"), ("u1", "Ann")][..],
    ] {
        let mut p = page();
        p.set_users(pairs(users));
        let rust = [p.top().to_string(), p.side().to_string(), p.talk().to_string()];
        assert_eq!(rust, evaluated(users), "{users:?}");
        let unique = users.iter().all(|(id, name)| {
            users.iter().all(|(other, said)| id != other || name == said)
        });
        assert_eq!(!rust[0].contains("missing"), unique, "{users:?}: {}", rust[0]);
        assert!(!rust[2].contains("Annie") && !rust[2].contains("Bob"), "{users:?}: {}", rust[2]);
    }
}

#[test]
fn nothing_left_for_run_time_could_have_been_worked_out_while_compiling() {
    // the page as `reactive_page.rs` reads it, its `include`s relative to its file
    let src = "include \"examples/reactive_page/page.graph\";";
    let steps = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::constant_steps(ts).expect("builds")
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(steps, Vec::<String>::new());
}

/// A text output is lent by the struct (`fn top(&self) -> &str`): several can be held at
/// once.
#[test]
fn outputs_are_lent_by_the_struct() {
    let p = page();
    let top = p.top();
    assert!(top.contains("Ann"), "{top}");
    // and two outputs at once
    let (top, whole) = (p.top(), p.shown());
    assert!(whole.contains(top), "{whole}");
    assert!(whole.starts_with("<main><header>"), "{whole}");
}

/// The page in a browser is changed where it changed: a part before and after a change,
/// read back as its tree of elements (`graph_html::patch::parse`), gives the commands
/// (`graph_html::patch::diff`).
#[test]
fn a_change_gives_the_commands_that_change_the_page_in_place() {
    use graph_html::patch::{diff, parse, Command, Dom, Step::Place, Value};
    let mut p = page();
    let before = parse(p.top());
    // nothing shown changed: no commands
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    assert_eq!(diff(&before, &parse(p.top())), []);
    // another user: one text of the header changes, and that is the one command
    p.set_selected(String::from("u2"));
    let now = parse(p.top());
    let changes = diff(&before, &now);
    assert_eq!(changes, [Command::TextChange { at: vec![Place(0), Place(1), Place(0)], text: "Bo".into() }]);
    // carried out on the page as it was, the commands give the page as it is
    let mut shown = Dom::page(&before);
    shown.apply(&changes);
    assert_eq!(shown.settled(), Dom::page(&now).settled());
    // a user nobody knows: the class of the `span` and its text, two commands
    p.set_selected(String::from("u9"));
    let unknown = parse(p.top());
    assert_eq!(
        diff(&now, &unknown),
        [
            Command::AttributeChange { at: vec![Place(0), Place(1)], name: "class".into(), value: Value::Text("user missing".into()) },
            Command::TextChange { at: vec![Place(0), Place(1), Place(0)], text: "u9".into() },
        ]
    );
    // the same page again: no commands
    assert_eq!(diff(&unknown, &unknown), []);
}
