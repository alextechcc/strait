//! `x: in xs` where `xs` is worked out from inputs given while the program runs (book:
//! library/values-that-may-be-missing.md, "A set that depends on an input"): the set is the
//! members `xs` has once its inputs are given. Before they are, the compiler's set for `x` is
//! "a member of `xs`"; once they are, a value outside is refused, naming the value and the set.

use graph_compiler::Source;

fn evaluate(src: &str) -> Result<graph_compiler::book::BookProgram, graph_compiler::Error> {
    Source::text(src).evaluate()
}

/// The error of a program that does not build, as `code: message`.
fn refusal(src: &str) -> String {
    match evaluate(src) {
        Ok(_) => panic!("builds:\n{src}"),
        Err(e) => format!("{}: {}", e.code, e.message),
    }
}

fn show(src: &str, name: &str) -> String {
    let p = evaluate(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    p.show(name).unwrap_or_else(|e| panic!("{name}: {e}"))
}

const IDS: &str = "ids: [Str; _];\nselected: in ids;\n";

const USERS: &str = "UserId: Str: r\"u[0-9]+\";
users[who for [who, name] in [[UserId, Str]; _]]: name;
users: {};
selected: in [k for [k, _] in users];
comments: [{ author: in [k for [k, _] in users], words: Str }; _];
";

#[test]
fn in_a_list_given_later_builds_and_is_a_member_of_it() {
    // nothing given: the program builds, and `selected` is a member of a list of texts
    let p = evaluate(IDS).unwrap();
    assert_eq!(p.type_of("selected").unwrap(), "Str");
    // given: one of the members
    assert_eq!(show(&format!("{IDS}ids: [\"a\", \"b\"];\nselected: \"b\";"), "selected"), "\"b\"");
    // the set alone is the members of the list given
    assert_eq!(show(&format!("{IDS}ids: [\"a\", \"b\", \"a\"];\nn: (in ids).len;"), "n"), "2");
}

#[test]
fn a_value_not_in_the_list_given_is_refused_naming_the_value_and_the_set() {
    let why = refusal(&format!("{IDS}ids: [\"a\", \"b\"];\nselected: \"c\";"));
    assert!(why.starts_with("E-NEVER"), "{why}");
    assert!(why.contains("`\"c\"`") && why.contains("`in ids`"), "{why}");
    // the empty list has no member
    assert!(evaluate(&format!("{IDS}ids: [];\nselected: \"a\";")).is_err());
}

#[test]
fn the_names_of_a_map_given_later_are_a_set() {
    let p = evaluate(USERS).unwrap();
    // a member of the names, each a `UserId`
    assert_eq!(p.type_of("selected").unwrap(), "r\"u[0-9]+\"");
    let given = format!("{USERS}users: {{ self[\"u1\"]: \"Ann\", self[\"u2\"]: \"Bo\" }};\n");
    let ok = format!("{given}selected: \"u2\";\ncomments: [{{ author: \"u1\", words: \"hi\" }}];");
    assert_eq!(show(&ok, "selected"), "\"u2\"");
    assert_eq!(show(&ok, "comments"), "[{ author: \"u1\", words: \"hi\" }]");
    // an id that is well formed but nobody's
    let why = refusal(&format!("{given}selected: \"u7\";"));
    assert!(why.contains("`\"u7\"`") && why.contains("`in [k for [k, _] in users]`"), "{why}");
    let why = refusal(&format!("{given}comments: [{{ author: \"u9\", words: \"hi\" }}];"));
    assert!(why.contains("comments[0].author") && why.contains("`\"u9\"`"), "{why}");
    // a user taken away with the comment that names them
    let fewer = format!("{USERS}users: {{ self[\"u2\"]: \"Bo\" }};\nselected: \"u2\";\ncomments: [];");
    assert_eq!(show(&fewer, "selected"), "\"u2\"");
}

#[test]
fn in_takes_a_list_and_a_struct_is_not_one() {
    // the names of a map are walked out of it; `in users` is not its names
    let why = refusal("users[who: Str]: Str;\nselected: in users;");
    assert!(why.starts_with("E-NOT-LIST"), "{why}");
    assert!(why.contains("in [k for [k, _] in s]"), "{why}");
}

#[test]
fn in_a_struct_the_field_is_tested_against_the_other_input() {
    let pick = "Pick: { ids: [Int32; _], sel: in ids, twice: sel * 2 };\n";
    assert_eq!(show(&format!("{pick}a: (Pick: {{ ids: [1, 2], sel: 2 }}).twice;"), "a"), "4");
    assert!(evaluate(&format!("{pick}a: (Pick: {{ ids: [1, 2], sel: 3 }}).twice;")).is_err());
    // a range whose end is another input
    let below = "B: { n: UInt8, i: in 0..n, j: i + 1 };\n";
    assert_eq!(show(&format!("{below}a: (B: {{ n: 3, i: 2 }}).j;"), "a"), "3");
    assert!(evaluate(&format!("{below}a: (B: {{ n: 3, i: 3 }}).j;")).is_err());
}


