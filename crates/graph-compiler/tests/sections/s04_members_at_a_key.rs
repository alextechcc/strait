//! Data structures, "Members at a key" (OPEN_QUESTIONS 139): one read, the member of a value
//! at a key. `x.name` is the read with the key written as a name, `x[k]` the same read with the
//! key worked out. A value's members are given one by one, or by a rule over any set of keys,
//! `{ k: T for k in S }`: the member at a key `x` in `S` is `T` with `k` standing for `x`.

use super::support::*;

// ---------------------------------------------------------------- a rule over any set of keys

#[test]
fn a_rule_over_numbers_gives_a_member_at_each() {
    let src = "double[n: Int]: n * 2;\n\
               a: double[4];\nb: double[-3];\nc: double[0];";
    shows(src, "a", "8");
    shows(src, "b", "-6");
    shows(src, "c", "0");
}

#[test]
fn the_money_example() {
    // the designer's worked example: a type-class field with an input is a rule on the value
    let money = "Money: {\n\
                     cents: Int,\n\
                     plus[other: Money]: Money: { cents: ^cents + other.cents },\n\
                 };\n\
                 a: Money: { cents: 300 };\n\
                 b: Money: { cents: 450 };\n";
    shows(&format!("{money}total: a.plus[b].cents;"), "total", "750");
    // the member is a `Money`, with its own `plus`
    shows(&format!("{money}total: a.plus[b].plus[a].cents;"), "total", "1050");
    holds(&format!("{money}t: a.plus[b] is Money;"), "t");
}

#[test]
fn a_struct_key_gives_several_inputs() {
    // several inputs: the key is a struct
    let src = "joined[key: { parts: [Str; _], by: Str }]: (join: { parts: key.parts, by: key.by }).text;\n\
               v: joined[{ parts: [\"a\", \"b\", \"c\"], by: \"-\" }];";
    shows(src, "v", "\"a-b-c\"");
}

#[test]
fn the_key_must_be_in_the_set() {
    // a key no rule is about gives `None`, as a position past the end of a list does
    let src = "half[n: Int: % 2 == 0]: n / 2;\n\
               a: half[6];\nb: half[7];\nc: half[7] or 0;";
    shows(src, "a", "3");
    shows(src, "b", "None");
    shows(src, "c", "0");
    // a name nothing gives, written in the program, is the error `.name` gives
    does_not_build("half[n: Int]: n / 2;\nc: half[\"x\"];");
    does_not_build("half[n: Int]: n / 2;\nc: half.x;");
    let money = "Money: { cents: Int };\nscale[m: Money]: m.cents * 2;\n";
    shows(&format!("{money}v: scale[Money: {{ cents: 4 }}];"), "v", "8");
    shows(&format!("{money}v: scale[{{ dollars: 4 }}];"), "v", "None");
    // a struct with no rule has no member at a key that is not a name
    shows("p: { x: 1 };\nv: p[2.5];", "v", "None");
}

#[test]
fn two_rules_about_one_key_meet() {
    let src = "r: { n: Int for n in Int }: { n: > 0 for n in Int: > 5 };\n\
               a: r[7];\nb: r[-1];";
    assert_eq!(type_of(src, "b"), "Int");
    let a = type_of(src, "a");
    assert!(a.contains("> 0") || a.contains(">= 1"), "{a}");
    // a rule and another that says `never` of a key: no value there
    fails("r: { n: n for n in Int }: { n: never for n in Int: > 5 };\nv: r[7];", "v");
}

#[test]
fn a_set_as_the_key_gives_the_set_of_members() {
    assert_eq!(type_of("double[n: Int]: n * 2;\nv: double[1 | 2 | 3];", "v"), "2 | 4 | 6");
    // the keys outside the rule's give `None`
    assert_eq!(type_of("half[n: Int: % 2 == 0]: n / 2;\nv: half[2 | 3];", "v"), "1 | None");
    // a set of names, each its field
    assert_eq!(type_of("p: { x: 1, y: 2 };\nv: p[\"x\" | \"y\"];", "v"), "1 | 2");
}

#[test]
fn members_are_kept_per_key() {
    // each member is worked out once: `fib[30]` reads every member below it, each once
    let fib = "fib[n: Nat]: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] };\n";
    shows(&format!("{fib}v: fib[30];"), "v", "832040");
    shows(&format!("{fib}v: fib[90];"), "v", "2880067194370816120");
    // a key outside `Nat`
    shows(&format!("{fib}v: fib[-1];"), "v", "None");
}

#[test]
fn a_member_that_needs_itself_has_no_value() {
    fails("loop[n: Int]: loop[n] + 1;\nv: loop[3];", "v");
}

#[test]
fn a_rule_over_texts_is_read_by_name_as_before() {
    let src = "Named[k: Str]: { name: k };\nv: Named[\"a\"].name;\nw: Named.b.name;";
    shows(src, "v", "\"a\"");
    shows(src, "w", "\"b\"");
}

#[test]
fn lists_are_read_by_position_as_before() {
    let src = "xs: [10, 20, 30];\na: xs[1];\nb: xs[-1];\nc: xs[5];";
    shows(src, "a", "20");
    shows(src, "b", "30");
    shows(src, "c", "None");
    // a list is still walked by a `for` in braces over a range it ends
    shows("r: { k: k * 2 for k in 0..3 };\nv: r[2];", "v", "4");
}

#[test]
fn a_rule_writes_no_field() {
    // (a walk lists only what every struct has, `self`)
    shows("double[n: Int]: n * 2;\nv: [k for k: _ in double];", "v", "[\"self\"]");
}


#[test]
fn a_key_given_in_a_narrowed_struct() {
    let src = "double[n: Int]: n * 2;\nf: { n: Int32, d: double[n] };\nv: (f: { n: 21 }).d;";
    shows(src, "v", "42");
}

#[test]
fn a_rule_reading_itself_at_a_set_of_keys_says_its_set() {
    // at a set of keys a rule that reads its own members is the set it says they are in, as
    // a field that combines with itself is; saying none is refused, with what to write
    let fib = "fib[n: Nat]: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] };\n";
    let e = source(&format!("{fib}v: fib[Nat];")).evaluate().and_then(|p| p.show("v")).err().expect("no set said");
    assert_eq!(e.code, "E-RULE", "{e}");
    assert!(e.to_string().contains("UInt64: …"), "{e}");
    let said = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 } };\n";
    holds(&format!("{said}v: fib[Nat] is UInt64;"), "v");
    shows(&format!("{said}v: fib[90];"), "v", "2880067194370816120");
}

#[test]
fn a_rule_reading_itself_in_a_later_arm_reads_its_own_keys() {
    // the `_` arm sees `n` without 0 and 1, so `n - 1` and `n - 2` are keys of the rule: the
    // rule written so is the rule that names the arm's part (`m`), at a set of keys and at one
    let under = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 } };\n";
    let named = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 } };\n";
    for fib in [under, named] {
        holds(&format!("{fib}v: fib[Nat] is UInt64;"), "v");
        assert_eq!(type_of(&format!("{fib}v: fib[Nat];"), "v"), "UInt64");
        for (n, f) in [(0, "0"), (1, "1"), (2, "1"), (30, "832040"), (90, "2880067194370816120"), (94, "0")] {
            shows(&format!("{fib}v: fib[{n}];"), "v", f);
        }
        let nth = "nth: { n: UInt8, number: fib[n] };\n";
        shows(&format!("{fib}{nth}v: (nth: {{ n: 40 }}).number;"), "v", "102334155");
    }
}

#[test]
fn none_from_a_key_no_rule_is_about_is_named_where_an_operator_refuses_it() {
    // `h[n]` with `n` any `Int8` may be `None` (the odd keys): the refusal names the read
    // and the keys, not `None`'s missing `add`
    let src = "h[n: Int: % 2 == 0]: n / 2;\nd: { n: Int8, r: h[n] + 1 };\nv: d.r;";
    let e = source(src).evaluate().and_then(|p| p.show("v")).err().expect("`None + 1` refused");
    assert_eq!(e.code, "E-NO-FIELD", "{e}");
    assert!(e.message.contains("`h[n]` may be `None`, which `+` cannot work on"), "{e}");
    assert!(e.to_string().contains("`n` may be any of `Int8`"), "{e}");
    assert!(e.to_string().contains("a key no rule is about gives `None`"), "{e}");
    // a list read past its end likewise
    let src = "o: { n: Int8, xs: [1, 2, 3], g: xs[n] + 1 };\nv: o.g;";
    let e = source(src).evaluate().and_then(|p| p.show("v")).err().expect("`None + 1` refused");
    assert!(e.message.contains("`xs[n]` may be `None`"), "{e}");
    // narrowed by a `match`, the key is the rule's: it builds
    let src = "h[n: Int: % 2 == 0]: n / 2;\nd: { n: Int8, r: match n { Int: % 2 == 0 => h[n] + 1, _ => 0 } };\nv: (d: { n: 8 }).r;";
    shows(src, "v", "5");
}

// ---------------------------------------------------------------- keys that are lists or structs

#[test]
fn a_rule_keyed_by_lists_reads_itself_at_the_rest() {
    let product = "Numbers: [Int; _];\n\
                   product[xs: Numbers]: match xs { [] => 1, [x, ..rest] => x * product[rest] };\n";
    shows(&format!("{product}v: product[[1, 2, 3, 4]];"), "v", "24");
    shows(&format!("{product}v: product[[]];"), "v", "1");
    // the set written where the rule is
    let distinct = "distinct: { xs: match xs {\n\
                        [] => [],\n\
                        [x, ..rest] => match x is in rest { true => distinct[rest], false => [x, ..distinct[rest]] },\n\
                    } for xs in [Int; _] };\n";
    shows(&format!("{distinct}v: distinct[[1, 2, 1, 3, 2]];"), "v", "[1, 3, 2]");
    // the member's set before it, and the `match` reading the key
    let sum = "sum_of: { xs: Nat: match xs { [] => 0, [x, ..rest] => x + sum_of[rest] } for xs in [Nat; _] };\n";
    shows(&format!("{sum}v: sum_of[[1, 2, 3]];"), "v", "6");
}

#[test]
fn a_field_holding_a_set_of_lists_is_walked() {
    // a list given later: walked as one, a field for each member
    let s = "s: { names: [Str; _], seen: { m: None for m in names } };\n";
    shows(&format!("{s}t: (s: {{ names: [\"a\", \"b\", \"a\"] }}).seen;"), "t", "{ a: None, b: None }");
}

#[test]
fn a_rule_keyed_by_structs_reads_their_fields() {
    let area = "area[p: { w: Int, h: Int }]: p.w * p.h;\n";
    shows(&format!("{area}v: area[{{ w: 3, h: 4 }}];"), "v", "12");
    let mul = "Quantity: { value: Number, unit: Str };\n\
               mul[p: { left: Number, right: Quantity }]: Quantity: { value: p.left * p.right.value, unit: p.right.unit };\n";
    shows(&format!("{mul}v: mul[{{ left: 2, right: Quantity: {{ value: 5, unit: \"m\" }} }}].value;"), "v", "10");
}

#[test]
fn a_rule_that_says_the_set_of_the_members_meets_one_that_reads_itself() {
    // the set of the members said by one rule, what they are by another: met, as a set said
    // before a field's value is
    let fib = "fib: { n: UInt64 for n in Nat }: { n: match n { 0 => 0, 1 => 1, _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 } } for n in Nat };\n";
    shows(&format!("{fib}v: fib[30];"), "v", "832040");
    let nth = "nth: { n: UInt8, number: fib[n] };\n";
    shows(&format!("{fib}{nth}v: (nth: {{ n: 40 }}).number;"), "v", "102334155");
    shows("g: { n: Int for n in Int }: { n: 7 for n in Int: > 5 };\nv: g[9];", "v", "7");
    fails("g: { n: n for n in Int }: { n: 7 for n in Int: > 5 };\nv: g[9];", "v");
}

#[test]
fn a_recurrence_over_a_list_holds_a_window() {
    // a rule over lists that reads itself at the list's rest is worked out from `[]` up, each
    // member from the one before; its members are structs, worked out as they are made
    let running = "running: { xs: match xs {\n\
                       [] => { total: 0, count: 0 },\n\
                       [x, ..rest] => { before: running[rest], total: before.total + x, count: before.count + 1 },\n\
                   } for xs in [Int; _] };\n";
    shows(&format!("{running}v: running[[3, 4, 5]].total;"), "v", "12");
    shows(&format!("{running}v: running[[3, 4, 5]].before.before.total;"), "v", "5");
    shows(&format!("{running}big: [k for k in 0..20000];\nv: running[big].count;"), "v", "20000");
    let fold = "steps: { xs: match xs { [] => 1, [x, ..rest] => (steps[rest] * 3 + x) % 1000007 } for xs in [Int; _] };\n";
    shows(&format!("{fold}big: [k for k in 0..50000];\nv: steps[big] >= 0;"), "v", "true");
}

// ---------------------------------------------------------------- the forms of question 145

#[test]
fn a_rule_is_written_after_its_name_with_its_key_a_pattern() {
    shows("double[n: Int]: n * 2;\nv: double[4];", "v", "8");
    let fib = "fib[n: Nat]: UInt64: match n { 0 => 0, 1 => 1, _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 } };\n";
    shows(&format!("{fib}v: fib[90];"), "v", "2880067194370816120");
    let nth = "nth: { n: UInt8, number: fib[n] };\n";
    shows(&format!("{fib}{nth}v: (nth: {{ n: 40 }}).number;"), "v", "102334155");
    // a signature and the rule, two statements that meet
    let split = "f[n: Nat]: UInt64;\nf[n: Nat]: match n { 0 => 0, 1 => 1, _ => match f[n - 1] + f[n - 2] { s: UInt64 => s, _ => 0 } };\n";
    shows(&format!("{split}v: f[30];"), "v", "832040");
    // a base case and the rest, over keys that do not overlap
    shows("g[0]: 1;\ng[n: Nat: >= 1]: n * g[n - 1];\nv: g[5];", "v", "120");
    // a field of a type, read on its values
    let money = "Money: { cents: Int, plus[other: Money]: Money: { cents: ^cents + other.cents } };\n\
                 a: Money: { cents: 300 };\nb: Money: { cents: 450 };\n";
    shows(&format!("{money}v: a.plus[b].cents;"), "v", "750");
}

#[test]
fn a_struct_key_names_its_fields() {
    let area = "area[{ w: Number, h: Number }]: w * h;\n";
    shows(&format!("{area}v: area[{{ w: 3, h: 4 }}];"), "v", "12");
    let mul = "Quantity: { value: Number, unit: Str };\n\
               mul[{ left: Number, right: Quantity }]: Quantity: { value: left * right.value, unit: right.unit };\n";
    shows(&format!("{mul}v: mul[{{ left: 2, right: Quantity: {{ value: 5, unit: \"m\" }} }}].value;"), "v", "10");
}

#[test]
fn a_list_key_taken_apart_in_the_rule() {
    let product = "product[xs: [Int; _]]: match xs { [] => 1, [x, ..rest] => x * product[rest] };\n";
    shows(&format!("{product}v: product[[1, 2, 3, 4]];"), "v", "24");
    let running = "running[xs: [Int; _]]: match xs {\n\
                       [] => { total: 0, count: 0 },\n\
                       [x, ..rest] => { before: running[rest], total: before.total + x, count: before.count + 1 },\n\
                   };\n";
    shows(&format!("{running}big: [k for k in 0..20000];\nv: running[big].count;"), "v", "20000");
}

#[test]
fn a_walk_in_the_key_writes_a_member_for_each() {
    let people = "people: [{ name: \"ann\", age: 30 }, { name: \"bo\", age: 4 }];\n";
    shows(&format!("{people}by_name[p.name for p in people]: p.age;\nv: by_name.bo;"), "v", "4");
    // (a struct read as a map: its data, which leaves out what every struct has, `self`)
    shows("prices: { tea: 3, cake: 5 };\ndoubled[k for [k, v] in (data: { struct: prices }).value]: v * 2;\nout: doubled.cake;", "out", "10");
    // a name of the pattern that exists around meets it (`v` here is the file's 10): only the
    // pairs whose value is 10
    shows("prices: { tea: 3, cake: 10 };\nv: 10;\nhit[k for [k, v] in (data: { struct: prices }).value]: true;\nout: (data: { struct: hit }).names;", "out", "[\"cake\"]");
    // nested walks repeat `for`
    shows("parts: [[1, 2], [3]];\nflat: [m for part in parts for m in part];", "flat", "[1, 2, 3]");
    // a struct's fields walked as pairs, and a list of pairs taken apart
    shows("point: { x: 1, y: 2 };\nout: [f\"{k}={v}\" for [k, v] in (data: { struct: point }).value];", "out", "[\"x=1\", \"y=2\"]");
    shows("pairs: [[1, 2], [3, 4]];\nv: [a + b for [a, b] in pairs];", "v", "[3, 7]");
    // a bracket alone on the left still takes a list apart
    shows("[one, two]: [10, 20];\nv: one + two;", "v", "30");
}
