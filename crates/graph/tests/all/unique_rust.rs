//! A list with no member twice (OPEN_QUESTIONS 88): the library's `is_unique`, written in
//! the prelude (each member compared with `==` to those after it), is in Rust a `HashSet`
//! that stops at the first repeat (whole numbers, texts) or a sort and a scan (floats). Rust
//! and the evaluator agree on lists with and without repeats, as a condition at the door of
//! `new` and `update`, as a `Checked` type's `valid_if`, as an output, and for a list of known length whose
//! members Rust gives (`[a, b, c].is_unique`).

mod unique {
    graph::graph! {
        Users:   { ids: [Int32; _], ids.is_unique: true, count: ids.len };
        Tags:    Checked: { names: [Str; _], valid_if: names.is_unique, count: names.len };
        Samples: { xs: [F64; _], xs.is_unique: true, count: xs.len };
        Fresh:   { xs: [Int32; _], fresh: xs.is_unique };
        Pairs:   { ps: [[Int32, Int32]; _], fresh: ps.is_unique };
        Three:   { a: Int32, b: Int32, c: Int32, fresh: [a, b, c].is_unique };
        Users.build.visible: true; Tags.build.visible: true; Samples.build.visible: true; Fresh.build.visible: true; Pairs.build.visible: true; Three.build.visible: true;
    }
}
use unique::*;

const USERS: &str = "Users: { ids: [Int32; _], ids.is_unique: true, count: ids.len };";
const TAGS: &str = "Tags: Checked: { names: [Str; _], valid_if: names.is_unique, count: names.len };";

/// What the evaluator says of `xs.is_unique`, the list written in the language.
fn evaluated(list: &str) -> bool {
    let src = format!("r: {list}.is_unique;");
    let p = graph_compiler::Source::text(&src).evaluate().unwrap_or_else(|e| panic!("{src}: {e}"));
    match p.show("r").unwrap().as_str() {
        "true" => true,
        "false" => false,
        other => panic!("{src}: {other}"),
    }
}

/// Whether the evaluator takes `S: { field: list }` (`count` read), or refuses it.
fn evaluated_takes(def: &str, s: &str, field: &str, list: &str) -> bool {
    let src = format!("{def}\nu: {s}: {{ {field}: {list} }};\nn: u.count;");
    graph_compiler::Source::text(&src).evaluate().and_then(|p| p.show("n")).is_ok()
}

fn int_lists() -> Vec<Vec<i32>> {
    let mut out = vec![
        vec![],
        vec![5],
        vec![5, 5],
        vec![1, 2, 3],
        vec![3, 1, 2, 1],
        vec![-4, 10, 0, 7],
        vec![i32::MIN, i32::MAX, 0],
        vec![i32::MAX, i32::MAX],
    ];
    // longer ones: every member different, then one repeat at the end
    let long: Vec<i32> = (0..120).map(|i| (i * 37) % 1000 - 500).collect();
    out.push(long.clone());
    let mut again = long.clone();
    again.push(long[60]);
    out.push(again);
    out
}

fn written<T: std::fmt::Display>(xs: &[T]) -> String {
    format!("[{}]", xs.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

#[test]
fn whole_numbers_agree_at_the_door_and_as_an_output() {
    for xs in int_lists() {
        let lit = written(&xs);
        let want = evaluated(&lit);
        let ids: graph_std::VecList<i32> = xs.clone().into();
        // as a condition: `new` refuses a list with a repeat, as the evaluator does
        let rust = Users::new(UsersInputs { ids: ids.clone() });
        assert_eq!(rust.is_ok(), want, "{lit}");
        assert_eq!(evaluated_takes(USERS, "Users", "ids", &lit), want, "{lit}");
        if let Err(e) = rust {
            assert_eq!((e.set, e.inputs), ("Users", "ids"), "{e}");
            assert!(e.to_string().contains("ids.is_unique"), "{e}");
        }
        // as an output
        assert_eq!(Fresh::new(FreshInputs { xs: ids }).fresh(), want, "{lit}");
    }
}

#[test]
fn an_update_with_a_repeat_is_refused_and_changes_nothing() {
    let mut u = Users::new(UsersInputs { ids: vec![3, 1, 2].into() }).unwrap();
    assert_eq!(u.count(), 3);
    assert!(u.set_ids(vec![7, 8, 7]).is_err());
    assert_eq!(u.inputs().ids, graph_std::VecList::from(vec![3, 1, 2]));
    assert_eq!(u.count(), 3);
    u.update(|i| i.ids = vec![9].into()).unwrap();
    assert_eq!(u.count(), 1);
}

#[test]
fn texts_agree_as_a_type() {
    let lists: [&[&str]; 6] = [&[], &["a"], &["a", "b"], &["a", "A"], &["a", "b", "a"], &["", " ", ""]];
    for names in lists {
        let lit = format!("[{}]", names.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join(", "));
        let want = evaluated(&lit);
        let v: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        let rust = Tags::new(TagsInputs { names: v.into() });
        assert_eq!(rust.is_ok(), want, "{lit}");
        assert_eq!(evaluated_takes(TAGS, "Tags", "names", &lit), want, "{lit}");
    }
}

#[test]
fn floats_agree() {
    // (floats as the program runs: `-0.0 == 0.0`, and a `NaN` is `==` to nothing)
    let lists: [&[f64]; 7] = [
        &[],
        &[0.5],
        &[0.5, 1.5, -0.5],
        &[1.5, 0.5, 1.5],
        &[0.1, 0.2, 0.30000000000000004, 0.3],
        &[-0.0, 1.0, 0.0],
        &[f64::NAN, 1.0, f64::NAN],
    ];
    for xs in lists {
        // what `==` says of each pair, as the written definition asks it
        let want = (0..xs.len()).all(|i| (i + 1..xs.len()).all(|j| xs[i] != xs[j]));
        let rust = Samples::new(SamplesInputs { xs: xs.to_vec().into() });
        assert_eq!(rust.is_ok(), want, "{xs:?}");
        // the same lists written in the language, where the floats are written out
        if xs.iter().all(|x| x.is_finite()) {
            let lit = format!("[{}]", xs.iter().map(|x| format!("{x:?}f64")).collect::<Vec<_>>().join(", "));
            assert_eq!(evaluated(&lit), want, "{lit}");
        }
    }
}

#[test]
fn lists_of_lists_and_members_given_one_by_one_agree() {
    for (ps, lit) in [
        (vec![(1, 2), (2, 1)], "[[1, 2], [2, 1]]"),
        (vec![(1, 2), (3, 4), (1, 2)], "[[1, 2], [3, 4], [1, 2]]"),
        (vec![], "[]"),
    ] {
        let rust = Pairs::new(PairsInputs { ps: ps.into() }).fresh();
        assert_eq!(rust, evaluated(lit), "{lit}");
    }
    for (a, b, c) in [(1, 2, 3), (1, 2, 1), (4, 4, 4), (0, -1, -1)] {
        let rust = Three::new(ThreeInputs { a, b, c }).fresh();
        assert_eq!(rust, evaluated(&format!("[{a}, {b}, {c}]")), "{a} {b} {c}");
    }
}
