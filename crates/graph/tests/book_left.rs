//! Book section 13, "Seeing what is left": what compiling leaves, as source and as steps.

use graph_compiler::book::compile_book;

fn units_with(extra: &str) -> String {
    let units = include_str!("../examples/units_book/units.graph");
    format!("{units}\n{extra}")
}

const PACE: &str = "pace: { distance: Kilometres & { amount: Float64 },
        taken:    Hours & { amount: Float64 },
        speed:    distance / taken };";

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn what_is_left_of_pace() {
    let p = compile_book(&units_with(PACE)).expect("builds");
    let left = p.what_is_left("pace").expect("written");
    println!("{left}");
    let want = r#"
pace_speed_unit: { dims: { A: 0, K: 0, cd: 0, kg: 0, m: 1, mol: 0, s: -1 }, offset: 0, scale: 5 / 18, short_name: "km/h" };

pace: {
    distance: Kilometres & { amount: Float64 },
    speed: Quantity & { amount: distance.amount / taken.amount, unit: pace_speed_unit },
    taken: Hours & { amount: Float64 },
};
"#;
    assert_eq!(squash(&left), squash(want));
}

#[test]
fn what_is_left_of_pace_given_its_inputs_is_its_value() {
    let p = compile_book(&units_with(&format!(
        "{PACE}\ngiven: pace & {{ distance: {{ amount: 12.5.float }}, taken: {{ amount: 0.25.float }} }};"
    )))
    .expect("builds");
    let left = p.what_is_left("given").expect("written");
    println!("{left}");
    assert!(squash(&left).contains("amount: 50.float"), "{left}");
    // nothing waits: no step of the inputs is left
    assert!(!left.contains("distance.amount"), "{left}");
}

#[test]
fn each_step_left_remembers_its_statement() {
    let p = compile_book(&units_with(PACE)).expect("builds");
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
