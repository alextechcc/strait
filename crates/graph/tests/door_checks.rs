//! Rule 4 (the analysis "total" design, accepted): Rust's inputs are checked at the door for
//! every reason. A struct with a field that may have no value for some inputs builds; `new`
//! and `set_…` test that every such field has a value for the inputs given, and return
//! `Err(Refusal)` otherwise (a refused setter keeps the old value). An input whose set is
//! narrower than its Rust type is a type of its own, tested by its `new` (question 80).

mod clamp {
    graph::graph! {
        clamp: { n: Int32, value: Int8: n };
        export clamp;
    }
}

#[test]
fn rule4_clamp_from_rust() {
    let g = clamp::Clamp::new(clamp::ClampInputs { n: 5 }).expect("5 is an Int8");
    assert_eq!(g.value(), 5);
    assert!(clamp::Clamp::new(clamp::ClampInputs { n: 300 }).is_err());
    assert!(clamp::Clamp::new(clamp::ClampInputs { n: -128 }).is_ok());
    assert!(clamp::Clamp::new(clamp::ClampInputs { n: -129 }).is_err());
}

mod room {
    graph::graph! {
        room: { w: Int32, h: Int32, left: w % h };
        export room;
    }
}

#[test]
fn rule4_room_with_h_zero_is_refused() {
    assert!(room::Room::new(room::RoomInputs { w: 7, h: 0 }).is_err());
    let g = room::Room::new(room::RoomInputs { w: 7, h: 2 }).unwrap();
    assert_eq!(g.left(), 1);
}

mod both {
    graph::graph! {
        s: { n: Int32, n > 0: true, small: Int8: n };
        export s;
    }
}

#[test]
fn rule4_a_condition_and_a_computed_emptiness_together() {
    assert!(
        both::S::new(both::SInputs { n: -1 }).is_err(),
        "the condition"
    );
    assert!(
        both::S::new(both::SInputs { n: 300 }).is_err(),
        "the empty field"
    );
    let g = both::S::new(both::SInputs { n: 5 }).unwrap();
    assert_eq!(g.small(), 5);
}

#[test]
fn rule4_a_setter_that_would_empty_the_struct_is_refused_and_keeps_the_old_value() {
    let mut g = clamp::Clamp::new(clamp::ClampInputs { n: 5 }).unwrap();
    assert!(g.set_n(300).is_err());
    assert_eq!(g.value(), 5);
    g.set_n(-7).unwrap();
    assert_eq!(g.value(), -7);
    let mut r = room::Room::new(room::RoomInputs { w: 7, h: 3 }).unwrap();
    assert!(r.set_h(0).is_err());
    assert_eq!(r.left(), 1);
}

mod clamped {
    // section 6: written with a `match`, every `Int32` has a value, so there is no door test
    graph::graph! {
        clamp: { n: Int32, value: Int8: match n {
            m: Int8 => m,
            > 127    => 127,
            _        => -128,
        } };
        export clamp;
    }
}

#[test]
fn rule4_the_books_clamp_with_a_match_builds_without_a_door_test() {
    // `new` returns the struct itself, not a `Result`
    let mut g: clamped::Clamp = clamped::Clamp::new(clamped::ClampInputs { n: 300 });
    assert_eq!(g.value(), 127);
    g.set_n(-1000);
    assert_eq!(g.value(), -128);
}

// `Int64: w / h` is empty when the quotient is not whole: the quotient is a `Ratio<i64>`
// as the program runs, so the test is made at the door (it was an error before exact numbers
// that are not whole had a Rust form)
mod quotient {
    graph::graph! {
        r: { w: Int32, h: Int32, q: Int64: w / h };
        export r;
    }
}

#[test]
fn rule4_an_emptiness_of_a_quotient_is_tested_at_the_door() {
    use quotient::*;
    let mut g = R::new(RInputs { w: 12, h: 4 }).unwrap();
    assert_eq!(g.q(), 3);
    assert!(g.set_w(13).is_err());
    assert!(g.set_h(0).is_err());
    assert!(R::new(RInputs { w: 1, h: 2 }).is_err());
    g.set_h(-6).unwrap();
    assert_eq!(g.q(), -2);
}

mod partial_match {
    graph::graph! {
        positive: { n: Int32, value: Int32: match n { m: > 0 => m, _ => never } };
        export positive;
        // the same gap said as a condition of the struct: the one arm covers what is known
        by_condition: { n: Int32, n > 0: true, value: Int32: match n { m: > 0 => m } };
        export by_condition;
        // a gap said with two arms: the door tests both
        sign: { n: Int32, word: Int32: match n { m: 0 => m, m: > 0 => m, _ => never } };
        export sign;
        // a regex door test: the struct is made, with its test
        word: { t: Str, k: Int32: match t { r".*" => 1, _ => never } };
        export word;
    }
}

#[test]
fn a_gap_said_with_never_or_a_condition_is_tested_at_the_door() {
    use partial_match::*;
    let g = ByCondition::new(ByConditionInputs { n: 5 }).unwrap();
    assert_eq!(g.value(), 5);
    assert!(ByCondition::new(ByConditionInputs { n: 0 }).is_err());
    let mut s = Sign::new(SignInputs { n: 0 }).unwrap();
    assert_eq!(s.word(), 0);
    assert!(s.set_n(7).is_ok());
    assert_eq!(s.word(), 7);
    assert!(s.set_n(-1).is_err());
    assert!(Sign::new(SignInputs { n: -3 }).is_err());
    let w = Word::new(WordInputs { t: "ab".into() }).unwrap();
    assert_eq!(w.k(), 1);
    assert!(Word::new(WordInputs { t: "a\nb".into() }).is_err());
    // the refusal points at the field that would be empty (line 1 of the macro, column 37
    // is `value`), not at the start of the statement
    let e = Positive::new(PositiveInputs { n: 0 }).unwrap_err();
    assert_ne!(e.site.column, 0, "{e:?}");
}

#[test]
fn a_forgotten_arm_does_not_build() {
    let code = graph_compiler::Source::text(
        "positive: { n: Int32, value: Int32: match n { m: > 0 => m } }; export positive;",
    )
    .lower()
    .err()
    .expect("refused");
    assert_eq!(code.code, "E-MATCH");
    assert!(code.message.contains("no arm fits the values `< 1`"), "{}", code.message);
}

#[test]
fn a_kept_field_whose_next_value_may_be_refused_does_not_build() {
    // after a `step` `total` is what `next.total` was: no door tests it then, so a
    // struct that would be empty for some of those values is refused (13, 17, … and the
    // wrap past `i64::MAX` were written without a test)
    for next in ["Int64: match grown { t: < 10 => t, _ => never }", "Int64: grown"] {
        let src = format!(
            "acc: {{ step: Int32, total: Int64, grown: total + step, next: {{ total: {next} }} }}; export acc;"
        );
        let code = graph_codegen::expand(
            graph_compiler::Source::tokens(src.parse().unwrap()).relative_to(None),
            graph_codegen::Tooling::With,
        )
        .to_string();
        assert!(
            code.contains("E-NEVER: `acc` is exported, but has no Rust form:")
                && code.contains("kept field `total`"),
            "{code}"
        );
        assert!(!code.contains("pub struct Acc "), "{code}");
    }
}

#[test]
fn a_partial_match_checks_its_domain_at_the_rust_boundary() {
    use partial_match::*;
    let mut g = Positive::new(PositiveInputs { n: 5 }).unwrap();
    assert_eq!(g.value(), 5);
    assert!(Positive::new(PositiveInputs { n: 0 }).is_err());
    assert!(Positive::new(PositiveInputs { n: -1 }).is_err());
    assert!(g.set_n(0).is_err());
    assert_eq!(g.value(), 5);
    g.set_n(9).unwrap();
    assert_eq!(g.value(), 9);
}

// A kept field (book section 12) is given by Rust once, as its first value, and the program
// keeps it in its set from then on only because `next` is proven to stay in the set *given*
// that the kept value is in it. So the first value is tested at the door like any input.
mod kept_counter {
    graph::graph! {
        include "../../examples/tour/10_rust.graph";
    }
}

#[test]
fn a_kept_fields_first_value_is_tested_at_the_door() {
    use graph::graph_std::VecList;
    use kept_counter::*;
    let given = |count| CounterInputs {
        count,
        clicks: VecList::from(vec![1, 1, 1]),
    };
    // 500 is not in `count: in 0..=99`: refused by the set's type, with the reason the
    // program states
    let refused = Count::new(500).err().expect("500 is refused");
    assert_eq!(refused, Count::REFUSAL);
    assert!(Count::new(-1).is_err());
    assert!(Count::new(100).is_err());
    // 5 is in the set, and so is every count after it
    let mut c = Counter::new(given(Count::new(5).expect("5 is in 0..=99")));
    assert_eq!(c.inputs().count.get(), 5, "the kept value: the first value");
    assert_eq!((c.count(), c.big()), (8, false), "what `next` says of it");
    c.step();
    c.set_clicks(VecList::from(vec![1; 95]));
    assert_eq!((c.count(), c.big()), (3, false), "(8 + 95) % 100");
    // the ends of the set
    assert!(Count::new(0).is_ok());
    assert!(Count::new(99).is_ok());
}

/// The Rust a program becomes, as text.
fn expand(src: &str) -> String {
    graph_codegen::expand(
        graph_compiler::Source::tokens(src.parse().unwrap()).relative_to(None),
        graph_codegen::Tooling::With,
    )
    .to_string()
}

#[test]
fn a_kept_field_whose_rust_type_is_its_set_has_no_test() {
    // `Int32` is all of `i32`, and `in 0..=255` all of `u8`: nothing to test, so `new` is not
    // a `Result`
    for set in ["Int32", "in 0..=255"] {
        let code = expand(&format!(
            "c: {{ clicks: [Int32; _], count: {set}, next: {{ count: match ^count + clicks.len {{ n: {set} => n, _ => 0 }} }}, out: count }}; export c;"
        ));
        assert!(code.contains("pub struct C "), "{code}");
        assert!(code.contains("fn new (inputs : CInputs) -> Self"), "{code}");
        assert!(!code.contains("door_count"), "{code}");
    }
}

#[test]
fn a_kept_field_whose_set_leaves_out_0_makes_the_inputs_not_default() {
    let code = expand(
        "c: { clicks: [Int32; _], count: in 1..=99, next: { count: match ^count + clicks.len { n: in 1..=99 => n, _ => 1 } }, out: count }; export c;",
    );
    // the set is a type whose `new` tests it; the struct has nothing left to test
    assert!(code.contains("pub struct Count (i32)"), "{code}");
    assert!(code.contains("fn new (v : i32) -> Result < Self , Refusal >"), "{code}");
    assert!(code.contains("fn new (inputs : CInputs) -> Self"), "{code}");
    // `count: 0` is not in the set, so neither `Count` nor `CInputs` has a `Default`
    for name in ["pub struct Count", "pub struct CInputs"] {
        let at = code.find(name).unwrap();
        let derive = &code[code[..at].rfind("# [derive").unwrap()..at];
        assert!(!derive.contains("Default"), "{derive}");
    }
}

// ---------------------------------------------------------------- members written in braces

/// Lists whose members are structs written in braces, narrowed by a constant set, by another
/// input, or not at all (`crates/graph-codegen/tests/targets/members.rs`).
const MEMBERS: &str = "Users: 3 | 5 | 8;
Plain:    { comments: [{ user: Int32, text: Str }; _], count: comments.len };
Fixed:    { comments: [{ user: Users, text: Str }; _], count: comments.len };
Authored: { author: Int32, comments: [{ user: author, text: Str }; _], count: comments.len };
Thread:   { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
export Plain; export Fixed; export Authored; export Thread;";

mod members {
    graph::graph! {
        Users: 3 | 5 | 8;
        Plain:    { comments: [{ user: Int32, text: Str }; _], count: comments.len };
        Fixed:    { comments: [{ user: Users, text: Str }; _], count: comments.len };
        Authored: { author: Int32, comments: [{ user: author, text: Str }; _], count: comments.len };
        Thread:   { ids: [Int32; _], comments: [{ user: in ids, text: Str }; _], count: comments.len };
        export Plain; export Fixed; export Authored; export Thread;
    }
}

/// Whether the evaluator gives `name` given these fields (written as the language writes
/// them) a `count`.
fn evaluator_takes(name: &str, given: &str) -> bool {
    let src = format!("{MEMBERS}\nasked: ({name}: {{ {given} }}).count;");
    match graph_compiler::Source::text(&src).evaluate() {
        Ok(p) => p.show("asked").is_ok(),
        Err(_) => false,
    }
}

fn comments(users: &[i32]) -> graph_std::VecList<members::Comment> {
    graph_std::VecList::from_vec(users.iter().map(|&u| members::Comment { user: u, text: "hi".into() }).collect())
}

fn written(users: &[i32]) -> String {
    let cs: Vec<String> = users.iter().map(|u| format!("{{ user: {u}, text: \"hi\" }}")).collect();
    format!("[{}]", cs.join(", "))
}

#[test]
fn members_written_in_braces_are_tested_as_the_evaluator_tests_them() {
    use members::*;
    for users in [&[][..], &[3], &[3, 8, 5], &[4], &[3, 4]] {
        // nothing narrows `Plain`'s members: no test, and every list is taken
        let p = Plain::new(PlainInputs { comments: comments(users) });
        assert_eq!(p.count(), users.len() as i64);
        assert!(evaluator_takes("Plain", &format!("comments: {}", written(users))));
        // `Users`, a constant set: the list is of the set's type, tested by its `new`
        let typed = Comments::new(comments(users));
        let lang = evaluator_takes("Fixed", &format!("comments: {}", written(users)));
        assert_eq!(typed.is_ok(), lang, "Fixed {users:?}");
        assert_eq!(typed.is_ok(), users.iter().all(|u| [3, 5, 8].contains(u)), "Fixed {users:?}");
        if let Ok(comments) = typed {
            let f = Fixed::new(FixedInputs { comments });
            assert_eq!(f.count(), users.len() as i64);
        }
        // another input: a condition of the struct
        for author in [3, 4] {
            let rust = Authored::new(AuthoredInputs { author, comments: comments(users) }).is_ok();
            let lang = evaluator_takes("Authored", &format!("author: {author}, comments: {}", written(users)));
            assert_eq!(rust, lang, "Authored {author} {users:?}");
        }
        for ids in [&[][..], &[3, 4], &[3, 5, 8]] {
            let rust = Thread::new(ThreadInputs { ids: graph_std::VecList::from_vec(ids.to_vec()), comments: comments(users) }).is_ok();
            let lang = evaluator_takes("Thread", &format!("ids: {ids:?}, comments: {}", written(users)));
            assert_eq!(rust, lang, "Thread {ids:?} {users:?}");
        }
    }
    // a setter that would break the condition is refused, and the struct keeps what it had
    let mut t = Thread::new(ThreadInputs { ids: graph_std::VecList::from_vec(vec![3, 4]), comments: comments(&[4]) }).unwrap();
    assert!(t.set_ids(graph_std::VecList::from_vec(vec![3])).is_err());
    assert!(t.set_comments(comments(&[5])).is_err());
    t.set_comments(comments(&[3, 4, 3])).unwrap();
    assert_eq!(t.count(), 3);
    let mut f = Fixed::new(FixedInputs { comments: Comments::new(comments(&[3])).unwrap() });
    assert!(Comments::new(comments(&[7])).is_err());
    f.set_comments(Comments::new(comments(&[5, 8])).unwrap());
    assert_eq!(f.count(), 2);
}

// ---------------------------------------------------------------- `in` a list another input gives

/// Inputs said to be `in` a list or the names of a map that another input gives
/// (`crates/graph-codegen/tests/targets/picks.rs`): a condition of the struct.
const PICKS: &str = "Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 };
Viewer: {
    users:    { who: Str for who in Str },
    selected: in [k for k: _ in users],
    comments: [{ author: in [k for k: _ in users], words: Str }; _],
    shown:    selected,
    count:    comments.len,
};
export Pick; export Viewer;";

mod picks {
    graph::graph! {
        Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 };
        Viewer: {
            users:    { who: Str for who in Str },
            selected: in [k for k: _ in users],
            comments: [{ author: in [k for k: _ in users], words: Str }; _],
            shown:    selected,
            count:    comments.len,
        };
        export Pick; export Viewer;
    }
}

/// The evaluator's answer for `field` of `name` given these fields, or `None` when it
/// refuses them (with its message).
fn evaluator_gives(name: &str, given: &str, field: &str) -> Result<String, String> {
    let src = format!("{PICKS}\nasked: ({name}: {{ {given} }}).{field};");
    let p = graph_compiler::Source::text(&src).evaluate().map_err(|e| e.message.clone())?;
    p.show("asked").map_err(|e| e.message.clone())
}

#[test]
fn a_member_of_a_list_another_input_gives_is_tested_as_the_evaluator_tests_it() {
    use picks::*;
    for ids in [&[][..], &[1], &[1, 2, 3], &[3, 3]] {
        for sel in [0, 1, 2, 3] {
            let rust = Pick::new(PickInputs { sel, ids: graph_std::VecList::from_vec(ids.to_vec()) });
            let lang = evaluator_gives("Pick", &format!("ids: {ids:?}, sel: {sel}"), "twice");
            assert_eq!(rust.is_ok(), lang.is_ok(), "Pick {ids:?} {sel}: {lang:?}");
            assert_eq!(rust.is_ok(), ids.contains(&sel));
            if let (Ok(r), Ok(l)) = (&rust, &lang) {
                assert_eq!(r.twice().to_string(), *l);
            }
            // the evaluator names the field
            if let Err(why) = &lang {
                assert!(why.contains("`sel`"), "{why}");
            }
        }
    }
    let mut p = Pick::new(PickInputs { sel: 1, ids: vec![1, 2].into() }).unwrap();
    assert!(p.set_ids(graph_std::VecList::from_vec(vec![2])).is_err());
    assert!(p.set_sel(5).is_err());
    p.update(|i| {
        i.ids = vec![5].into();
        i.sel = 5;
    })
    .unwrap();
    assert_eq!(p.twice(), 10);
}

#[test]
fn a_name_of_a_map_another_input_gives_is_tested_as_the_evaluator_tests_it() {
    use picks::*;
    let maps: [&[(&str, &str)]; 3] = [&[], &[("u1", "Ann")], &[("u1", "Ann"), ("u2", "Bo")]];
    for users in maps {
        for selected in ["u1", "u2", "u3"] {
            for authors in [&[][..], &["u1"], &["u2", "u1"], &["u3"]] {
                let map: graph_runtime::Map<String, String> = users.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
                let cs: Vec<Comment> = authors.iter().map(|a| Comment { author: (*a).into(), words: "hi".into() }).collect();
                let rust = Viewer::new(ViewerInputs { users: map, selected: selected.into(), comments: cs.into() });
                let written_users: Vec<String> = users.iter().map(|(k, v)| format!("{k}: {v:?}")).collect();
                let written_cs: Vec<String> = authors.iter().map(|a| format!("{{ author: {a:?}, words: \"hi\" }}")).collect();
                let given = format!("users: {{ {} }}, selected: {selected:?}, comments: [{}]", written_users.join(", "), written_cs.join(", "));
                let lang = evaluator_gives("Viewer", &given, "shown");
                assert_eq!(rust.is_ok(), lang.is_ok(), "Viewer {given}: {lang:?}");
                let has = |k: &str| users.iter().any(|(u, _)| *u == k);
                assert_eq!(rust.is_ok(), has(selected) && authors.iter().all(|a| has(a)), "{given}");
                if let (Ok(r), Ok(l)) = (&rust, &lang) {
                    assert_eq!(format!("{:?}", r.shown()), *l);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- sets as types

/// A named set, an inline set and a set that is all of its Rust type, as one struct's inputs
/// (question 80: a set narrower than its Rust type is a type only its `new` makes).
const TALLY: &str = "Count: Int32: >= 0: <= 999;
Tally: { c: Count, n: Int32: > 0, m: Int32, total: c + n + m };
export Tally;";

mod tally {
    graph::graph! {
        Count: Int32: >= 0: <= 999;
        Tally: { c: Count, n: Int32: > 0, m: Int32, total: c + n + m };
        export Tally;
    }
}

/// The evaluator's `total` of `Tally` given these inputs, or `None` when it refuses them.
fn evaluator_total(c: i32, n: i32, m: i32) -> Option<String> {
    let src = format!("{TALLY}\nasked: (Tally: {{ c: {c}, n: {n}, m: {m} }}).total;");
    graph_compiler::Source::text(&src).evaluate().ok()?.show("asked").ok()
}

#[test]
fn a_named_set_and_an_inline_set_are_types_that_refuse_what_the_evaluator_refuses() {
    use tally::*;
    for c in [-1000, -1, 0, 1, 500, 999, 1000, i32::MIN, i32::MAX] {
        for n in [i32::MIN, -1, 0, 1, 7, i32::MAX] {
            let m = -3;
            let rust = match (Count::new(c), N::new(n)) {
                (Ok(c), Ok(n)) => {
                    let t = Tally::new(TallyInputs { c, n, m });
                    Some(t.total().to_string())
                }
                _ => None,
            };
            assert_eq!(rust, evaluator_total(c, n, m), "c = {c}, n = {n}");
        }
    }
    // the refusal names the set: the program's name for it, else the field's
    let e = Count::new(1000).unwrap_err();
    assert_eq!(e.set, "Count", "{e}");
    assert_eq!(e.inputs, "", "a set's own type reads no other input");
    assert_eq!(e, Count::REFUSAL);
    assert!(e.to_string().starts_with("not in `Count`: "), "{e}");
    let e = N::new(0).unwrap_err();
    assert_eq!(e.set, "n", "{e}");
    assert!(e.to_string().starts_with("not in `n`: "), "{e}");
    // what is made gives its value back
    assert_eq!(Count::new(42).unwrap().get(), 42);
    assert_eq!(N::new(i32::MAX).unwrap().get(), i32::MAX);
}

#[test]
fn a_set_that_is_all_of_its_rust_type_has_no_wrapper() {
    use tally::*;
    // `m: Int32` is every `i32`: the input is a plain `i32`, and the struct has nothing to
    // test, so `new` and the setters cannot fail
    let m: i32 = i32::MIN;
    let mut t = Tally::new(TallyInputs { c: Count::new(1).unwrap(), n: N::new(1).unwrap(), m });
    assert_eq!(t.total(), 2 + i64::from(i32::MIN));
    t.set_m(i32::MAX);
    t.set_c(Count::new(999).unwrap());
    assert_eq!(t.total(), 1000 + i64::from(i32::MAX));
    let inputs: TallyInputs = t.inputs().clone();
    let plain: i32 = inputs.m;
    assert_eq!((inputs.c.get(), inputs.n.get(), plain), (999, 1, i32::MAX));
    let code = expand(TALLY);
    assert!(code.contains("pub m : i32"), "{code}");
    assert!(code.contains("pub c : Count"), "{code}");
    assert!(code.contains("pub n : N"), "{code}");
    assert!(!code.contains("pub struct M "), "{code}");
}
