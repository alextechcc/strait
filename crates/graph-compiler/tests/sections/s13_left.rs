//! Book section 13, "Seeing what is left": what compiling leaves, as source and as steps.

fn units_with(extra: &str) -> String {
    let units = crate::support::units();
    format!("{units}\n{extra}")
}

const PACE: &str = "pace: { distance: Kilometres: { amount: F64 },
        taken:    Hours: { amount: F64 },
        speed:    distance / taken };";

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn what_is_left_of_pace() {
    let p = crate::support::source(&units_with(PACE))
        .evaluate()
        .expect("builds");
    let left = p.what_is_left("pace").expect("written");
    println!("{left}");
    let want = r#"
pace_speed_unit: { dims: { A: 0, K: 0, cd: 0, kg: 0, m: 1, mol: 0, s: -1 }, offset: 0, scale: 5 / 18, short_name: "km/h" };

pace: {
    distance: Kilometres: { amount: F64 },
    speed: Quantity: { amount: distance.amount / taken.amount, unit: pace_speed_unit },
    taken: Hours: { amount: F64 },
};
"#;
    assert_eq!(squash(&left), squash(want));
}

#[test]
fn what_is_left_of_pace_given_its_inputs_is_its_value() {
    let p = crate::support::source(&units_with(&format!(
        "{PACE}\ngiven: pace: {{ distance: {{ amount: 12.5f64 }}, taken: {{ amount: 0.25f64 }} }};"
    ))).evaluate()
    .expect("builds");
    let left = p.what_is_left("given").expect("written");
    println!("{left}");
    assert!(squash(&left).contains("amount: 50f64"), "{left}");
    // nothing waits: no step of the inputs is left
    assert!(!left.contains("distance.amount"), "{left}");
}

#[test]
fn each_step_left_remembers_its_statement() {
    let p = crate::support::source(&units_with(PACE))
        .evaluate()
        .expect("builds");
    let steps = p.steps("pace").expect("steps");
    for s in &steps {
        println!("{s:?}");
    }
    let div = steps
        .iter()
        .find(|s| s.op == "div")
        .expect("a division is left");
    // the division was worked out in the `div` of `Quantity`, in the arm it chose
    assert!(div.statement.contains("a.amount / b.amount"), "{div:?}");
    assert!(div.line > 0);
    let ins: Vec<&str> = div.reads.iter().map(|r| steps[*r].text.as_str()).collect();
    assert_eq!(ins, ["distance.amount", "taken.amount"]);
}

#[test]
fn what_is_left_tests_that_no_name_has_two_values_as_the_language_does() {
    // the test a map from pairs that arrive is made with: the names of the pairs, each pair
    // once, are each there once (not braces of a walk on `self`, which are never `NotUnique`,
    // OPEN_QUESTIONS 154)
    let src = "s: { xs: [[Str, Str]; _], m[k for [k, v] in xs]: v, n: match m { NotUnique => -1, f => 0 } };\n";
    let left = crate::support::program(src).what_is_left("s.n").expect("written");
    assert!(left.contains("[k for [k, _] in [[m[0], m[1]] for m in _.xs].distinct].is_unique"), "{left}");
    assert!(!left.contains("is NotUnique"), "{left}");
    // it is the language, and it says what the map says
    for (xs, unique) in [
        ("[[\"a\", \"x\"], [\"a\", \"y\"]]", "false"),
        ("[[\"a\", \"x\"], [\"a\", \"x\"], [\"b\", \"y\"]]", "true"),
        ("[]", "true"),
    ] {
        crate::support::shows(&format!("v: [k for [k, _] in {xs}.distinct].is_unique;"), "v", unique);
        let n = if unique == "true" { "0" } else { "-1" };
        // (`r`, not `v`: the walk's pattern `[k, v]` would read a name `v` of the file)
        crate::support::shows(&format!("{src}r: (s: {{ xs: {xs} }}).n;"), "r", n);
    }
}
