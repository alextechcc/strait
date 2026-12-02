//! Data structures, "Members at a key" (OPEN_QUESTIONS 139): one read, the member of a value
//! at a key. `x.name` is the read with the key written as a name, `x[k]` the same read with the
//! key worked out. A value's members are given one by one, or by a rule over any set of keys,
//! `{ k: T for k in S }`: the member at a key `x` in `S` is `T` with `k` standing for `x`.

use super::support::*;

// ---------------------------------------------------------------- a rule over any set of keys

#[test]
fn a_rule_over_numbers_gives_a_member_at_each() {
    let src = "double: { n: n * 2 for n in Int };\n\
               a: double[4];\nb: double[-3];\nc: double[0];";
    shows(src, "a", "8");
    shows(src, "b", "-6");
    shows(src, "c", "0");
}

#[test]
fn the_money_example() {
    // the designer's worked example: a type-class field with an input is a rule on the value
    let money = "Money: m: {\n\
                     cents: Int,\n\
                     plus:  { other: Money: { cents: m.cents + other.cents } for other in Money },\n\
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
    let src = "joined: { key: (join: { parts: key.parts, by: key.by }).text\n\
                   for key in { parts: [Str; _], by: Str } };\n\
               v: joined[{ parts: [\"a\", \"b\", \"c\"], by: \"-\" }];";
    shows(src, "v", "\"a-b-c\"");
}

#[test]
fn the_key_must_be_in_the_set() {
    // a key no rule is about gives `None`, as a position past the end of a list does
    let src = "half: { n: n / 2 for n in Int: % 2 == 0 };\n\
               a: half[6];\nb: half[7];\nc: half[7] ?? 0;";
    shows(src, "a", "3");
    shows(src, "b", "None");
    shows(src, "c", "0");
    // a name nothing gives, written in the program, is the error `.name` gives
    does_not_build("half: { n: n / 2 for n in Int };\nc: half[\"x\"];");
    does_not_build("half: { n: n / 2 for n in Int };\nc: half.x;");
    let money = "Money: { cents: Int };\nscale: { m: m.cents * 2 for m in Money };\n";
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
    assert_eq!(type_of("double: { n: n * 2 for n in Int };\nv: double[1 | 2 | 3];", "v"), "2 | 4 | 6");
    // the keys outside the rule's give `None`
    assert_eq!(type_of("half: { n: n / 2 for n in Int: % 2 == 0 };\nv: half[2 | 3];", "v"), "1 | None");
    // a set of names, each its field
    assert_eq!(type_of("p: { x: 1, y: 2 };\nv: p[\"x\" | \"y\"];", "v"), "1 | 2");
}

#[test]
fn members_are_kept_per_key() {
    // each member is worked out once: `fib[30]` reads every member below it, each once
    let fib = "fib: { n: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] } for n in Nat };\n";
    shows(&format!("{fib}v: fib[30];"), "v", "832040");
    shows(&format!("{fib}v: fib[90];"), "v", "2880067194370816120");
    // a key outside `Nat`
    shows(&format!("{fib}v: fib[-1];"), "v", "None");
}

#[test]
fn a_member_that_needs_itself_has_no_value() {
    fails("loop: { n: loop[n] + 1 for n in Int };\nv: loop[3];", "v");
}

#[test]
fn a_rule_over_texts_is_read_by_name_as_before() {
    let src = "Named: { k: { name: k } for k in Str };\nv: Named[\"a\"].name;\nw: Named.b.name;";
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
    shows("double: { n: n * 2 for n in Int };\nv: [k for k: _ in double].len;", "v", "0");
}


#[test]
fn a_key_given_in_a_narrowed_struct() {
    let src = "double: { n: n * 2 for n in Int };\nf: { n: Int32, d: double[n] };\nv: (f: { n: 21 }).d;";
    shows(src, "v", "42");
}

#[test]
fn a_rule_reading_itself_at_a_set_of_keys_says_its_set() {
    // at a set of keys a rule that reads its own members is the set it says they are in, as
    // a field that combines with itself is; saying none is refused, with what to write
    let fib = "fib: { n: match n { 0 => 0, 1 => 1, _ => fib[n - 1] + fib[n - 2] } for n in Nat };\n";
    let e = source(&format!("{fib}v: fib[Nat];")).evaluate().and_then(|p| p.show("v")).err().expect("no set said");
    assert_eq!(e.code, "E-RULE", "{e}");
    assert!(e.to_string().contains("UInt64: …"), "{e}");
    let said = "fib: { n: UInt64: match n { 0 => 0, 1 => 1, m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 } } for n in Nat };\n";
    holds(&format!("{said}v: fib[Nat] is UInt64;"), "v");
    shows(&format!("{said}v: fib[90];"), "v", "2880067194370816120");
}

#[test]
fn a_rule_reading_itself_in_a_later_arm_reads_its_own_keys() {
    // the `_` arm sees `n` without 0 and 1, so `n - 1` and `n - 2` are keys of the rule: the
    // rule written so is the rule that names the arm's part (`m`), at a set of keys and at one
    let under = "fib: { n: UInt64: match n { 0 => 0, 1 => 1, _ => match fib[n - 1] + fib[n - 2] { s: UInt64 => s, _ => 0 } } for n in Nat };\n";
    let named = "fib: { n: UInt64: match n { 0 => 0, 1 => 1, m => match fib[m - 1] + fib[m - 2] { s: UInt64 => s, _ => 0 } } for n in Nat };\n";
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
    let src = "h: { n: n / 2 for n in Int: % 2 == 0 };\nd: { n: Int8, r: h[n] + 1 };\nv: d.r;";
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
    let src = "h: { n: n / 2 for n in Int: % 2 == 0 };\nd: { n: Int8, r: match n { Int: % 2 == 0 => h[n] + 1, _ => 0 } };\nv: (d: { n: 8 }).r;";
    shows(src, "v", "5");
}
