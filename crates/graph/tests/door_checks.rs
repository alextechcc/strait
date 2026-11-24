//! Rule 4 (the analysis "total" design, accepted): Rust's inputs are checked at the door for
//! every reason. A struct with a field that may have no value for some inputs builds; `new`
//! and `set_…` test that every such field has a value for the inputs given, and return
//! `Err(Mismatch)` otherwise (a refused setter keeps the old value).

mod clamp {
    graph::graph! {
        clamp: { n: Int32, value: Int8: n };
        export clamp;
    }
}

#[test]
fn rule4_clamp_from_rust() {
    let mut g = clamp::Clamp::new(clamp::ClampInputs { n: 5 }).expect("5 is an Int8");
    assert_eq!(g.settle().value(), 5);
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
    let mut g = room::Room::new(room::RoomInputs { w: 7, h: 2 }).unwrap();
    assert_eq!(g.settle().left(), 1);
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
    let mut g = both::S::new(both::SInputs { n: 5 }).unwrap();
    assert_eq!(g.settle().small(), 5);
}

#[test]
fn rule4_a_setter_that_would_empty_the_struct_is_refused_and_keeps_the_old_value() {
    let mut g = clamp::Clamp::new(clamp::ClampInputs { n: 5 }).unwrap();
    assert!(g.set_n(300).is_err());
    assert_eq!(g.settle().value(), 5);
    g.set_n(-7).unwrap();
    assert_eq!(g.settle().value(), -7);
    let mut r = room::Room::new(room::RoomInputs { w: 7, h: 3 }).unwrap();
    assert!(r.set_h(0).is_err());
    assert_eq!(r.settle().left(), 1);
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
    assert_eq!(g.settle().value(), 127);
    g.set_n(-1000);
    assert_eq!(g.settle().value(), -128);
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
    assert_eq!(g.settle().q(), 3);
    assert!(g.set_w(13).is_err());
    assert!(g.set_h(0).is_err());
    assert!(R::new(RInputs { w: 1, h: 2 }).is_err());
    g.set_h(-6).unwrap();
    assert_eq!(g.settle().q(), -2);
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
    let mut g = ByCondition::new(ByConditionInputs { n: 5 }).unwrap();
    assert_eq!(g.settle().value(), 5);
    assert!(ByCondition::new(ByConditionInputs { n: 0 }).is_err());
    let mut s = Sign::new(SignInputs { n: 0 }).unwrap();
    assert_eq!(s.settle().word(), 0);
    assert!(s.set_n(7).is_ok());
    assert_eq!(s.settle().word(), 7);
    assert!(s.set_n(-1).is_err());
    assert!(Sign::new(SignInputs { n: -3 }).is_err());
    let mut w = Word::new(WordInputs { t: "ab".into() }).unwrap();
    assert_eq!(w.settle().k(), 1);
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
    // after the first settle `total` is what `next.total` was: no door tests it then, so a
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
    assert_eq!(g.settle().value(), 5);
    assert!(Positive::new(PositiveInputs { n: 0 }).is_err());
    assert!(Positive::new(PositiveInputs { n: -1 }).is_err());
    assert!(g.set_n(0).is_err());
    assert_eq!(g.settle().value(), 5);
    g.set_n(9).unwrap();
    assert_eq!(g.settle().value(), 9);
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
    // 500 is not in `count: in 0..=99`: refused, with the reason the program states
    let refused = Counter::new(given(500)).err().expect("500 is refused");
    assert_eq!(refused, Counter::COUNT_OUT_OF_RANGE);
    assert!(Counter::new(given(-1)).is_err());
    assert!(Counter::new(given(100)).is_err());
    // 5 is in the set, and so is every count after it
    let mut c = Counter::new(given(5)).expect("5 is in 0..=99");
    assert_eq!(c.count(), 5, "before a settle: the first value");
    let s = c.settle();
    assert_eq!((s.count(), s.big()), (8, false));
    c.set_clicks(VecList::from(vec![1; 95]));
    let s = c.settle();
    assert_eq!((s.count(), s.big()), (3, false), "(8 + 95) % 100");
    // the ends of the set
    assert!(Counter::new(given(0)).is_ok());
    assert!(Counter::new(given(99)).is_ok());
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
    assert!(code.contains("-> Result < Self , Mismatch >"), "{code}");
    assert!(code.contains("door_count"), "{code}");
    // `count: 0` is not in the set, so `CInputs` has no `Default`
    let inputs = &code[code.find("pub struct CInputs").unwrap() - 120..];
    let derive = &inputs[..120];
    assert!(!derive.contains("Default"), "{derive}");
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
        let mut p = Plain::new(PlainInputs { comments: comments(users) });
        assert_eq!(p.settle().count(), users.len() as i64);
        assert!(evaluator_takes("Plain", &format!("comments: {}", written(users))));
        // `Users`, a constant set: the list's door
        let rust = Fixed::new(FixedInputs { comments: comments(users) }).is_ok();
        let lang = evaluator_takes("Fixed", &format!("comments: {}", written(users)));
        assert_eq!(rust, lang, "Fixed {users:?}");
        assert_eq!(rust, users.iter().all(|u| [3, 5, 8].contains(u)), "Fixed {users:?}");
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
    assert_eq!(t.settle().count(), 3);
    let mut f = Fixed::new(FixedInputs { comments: comments(&[3]) }).unwrap();
    assert!(f.set_comments(comments(&[7])).is_err());
    assert_eq!(f.settle().count(), 1);
}
