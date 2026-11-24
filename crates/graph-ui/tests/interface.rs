//! Every primitive and container reads back what it writes, refuses what is not of the
//! type and says where; the derive does the same for structs and enums.

use graph_ui::{Interface, Json, Ui};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn back<T: Interface + PartialEq + std::fmt::Debug>(x: T) -> String {
    let j = x.to_json();
    // through the text, as it travels
    let again = T::from_json(&Json::parse(&j.to_string()).unwrap()).unwrap();
    assert_eq!(again, x);
    j.to_string()
}

fn refused<T: Interface + std::fmt::Debug>(json: &str) -> String {
    T::from_json(&Json::parse(json).unwrap()).unwrap_err().to_string()
}

#[test]
fn integers_have_their_real_bounds() {
    assert_eq!(u8::interface(), Ui::int("u8", 0, 255));
    assert_eq!(i64::interface(), Ui::int("i64", i64::MIN, i64::MAX));
    assert_eq!(
        u128::interface().to_json().to_string(),
        r#"{"kind":"int","type":"u128","min":"0","max":"340282366920938463463374607431768211455"}"#
    );
    assert_eq!(back(-128i8), "-128");
    assert_eq!(back(255u8), "255");
    // beyond what a browser's numbers keep, the digits are a text, and read back exactly
    assert_eq!(back(u64::MAX), "\"18446744073709551615\"");
    assert_eq!(back(i128::MIN), "\"-170141183460469231731687303715884105728\"");
    assert_eq!(back(999_999_999_999_999i64), "999999999999999");
    assert_eq!(refused::<u8>("256"), "256 is not a u8 (0 ..= 255)");
    assert_eq!(refused::<u8>("-1"), "-1 is not a u8 (0 ..= 255)");
    assert_eq!(refused::<i32>("1.5"), "1.5 is not a whole number");
    assert_eq!(refused::<i32>("1e3"), "1e3 is not a whole number");
    assert_eq!(refused::<i32>("\"abc\""), "abc is not a whole number");
    assert_eq!(refused::<i32>("true"), "expected a whole number, got a bool");
}

#[test]
fn floats_keep_nan_and_the_infinities() {
    assert_eq!(back(2.5f64), "2.5");
    assert_eq!(back(-0.1f32), "-0.1");
    assert_eq!(back(f64::INFINITY), "\"inf\"");
    assert_eq!(back(f32::NEG_INFINITY), "\"-inf\"");
    assert_eq!(f64::NAN.to_json().to_string(), "\"NaN\"");
    assert!(f64::from_json(&Json::str("NaN")).unwrap().is_nan());
    assert_eq!(f64::from_json(&Json::parse("1e3").unwrap()).unwrap(), 1000.0);
    // -0.0 stays itself
    assert!(f64::from_json(&(-0.0f64).to_json()).unwrap().is_sign_negative());
    // a number too large is refused, not rounded to infinity
    assert_eq!(refused::<f32>("1e40"), "1e40 is too large for an f32 (give inf by name)");
    assert_eq!(refused::<f64>("\"big\""), "\"big\" is not a number, NaN, inf or -inf");
}

#[test]
fn texts_and_characters() {
    assert_eq!(back("say \"hi\"\n\\ ü 🙂".to_string()), r#""say \"hi\"\n\\ ü 🙂""#);
    assert_eq!(back(String::new()), "\"\"");
    assert_eq!(back('x'), "\"x\"");
    assert_eq!(back('🙂'), "\"🙂\"");
    assert_eq!(char::from_json(&Json::parse(r#""\ud83d\ude42""#).unwrap()).unwrap(), '🙂');
    assert_eq!(refused::<char>("\"xy\""), "\"xy\" is 2 characters, not one");
    assert_eq!(refused::<String>("3"), "expected a text, got a number");
    assert_eq!(String::interface(), Ui::Str { pattern: None });
}

#[test]
fn options_lists_arrays_tuples_maps_sets() {
    assert_eq!(back(Some(3u8)), r#"{"some":3}"#);
    assert_eq!(back(None::<u8>), "null");
    // an option of an option keeps both
    assert_eq!(back(Some(None::<bool>)), r#"{"some":null}"#);
    assert_eq!(back(vec!["a".to_string(), "b".to_string()]), r#"["a","b"]"#);
    assert_eq!(back([1u8, 2, 3]), "[1,2,3]");
    assert_eq!(<[u8; 3]>::interface(), Ui::List { item: Box::new(u8::interface()), min: Some(3), max: Some(3) });
    assert_eq!(refused::<[u8; 3]>("[1,2]"), "2 members, not 3");
    assert_eq!(back((1i32, "x".to_string(), true)), r#"[1,"x",true]"#);
    assert_eq!(back(()), "null");
    let m: BTreeMap<String, Vec<i8>> = [("a".to_string(), vec![1]), ("b".to_string(), vec![])].into();
    assert_eq!(back(m), r#"[["a",[1]],["b",[]]]"#);
    // a key need not be a text
    let h: HashMap<(u8, u8), bool> = [((1, 2), true)].into();
    assert_eq!(back(h), "[[[1,2],true]]");
    let s: BTreeSet<char> = ['a', 'b'].into();
    assert_eq!(back(s), r#"["a","b"]"#);
    assert_eq!(refused::<BTreeSet<u8>>("[1,2,1]"), "[2]: this member is there twice");
    assert_eq!(refused::<BTreeMap<String, u8>>(r#"[["a",1],["a",2]]"#), "[1]: this key is there twice");
    // where a value is wrong is said by its path
    assert_eq!(refused::<Vec<(u8, String)>>(r#"[[1,"a"],[300,"b"]]"#), "[1][0]: 300 is not a u8 (0 ..= 255)");
    assert_eq!(refused::<BTreeMap<String, u8>>(r#"[["a",1],["b",-1]]"#), "[1].value: -1 is not a u8 (0 ..= 255)");
}

#[derive(Interface, Debug, PartialEq, Clone)]
struct Item {
    name: String,
    qty: u8,
}

#[derive(Interface, Debug, PartialEq)]
struct Marker;

#[derive(Interface, Debug, PartialEq)]
struct Celsius(f64);

#[derive(Interface, Debug, PartialEq)]
struct Pair<T>(T, T);

#[derive(Interface, Debug, PartialEq)]
enum Shape {
    Dot,
    Circle(f64),
    Line(i32, i32),
    Rect { w: u8, h: u8 },
    Group(Vec<Item>),
}

#[test]
fn derived_structs() {
    assert_eq!(
        Item::interface(),
        Ui::Struct {
            name: "Item".into(),
            fields: vec![("name".into(), String::interface()), ("qty".into(), u8::interface())],
        }
    );
    assert_eq!(back(Item { name: "pen".into(), qty: 2 }), r#"{"name":"pen","qty":2}"#);
    assert_eq!(refused::<Item>(r#"{"name":"pen"}"#), "qty: this field is not given");
    assert_eq!(refused::<Item>(r#"{"name":"pen","qty":"many"}"#), "qty: many is not a whole number");
    assert_eq!(refused::<Vec<Item>>(r#"[{"name":1,"qty":1}]"#), "[0].name: expected a text, got a number");
    assert_eq!(Marker::interface(), Ui::Unit);
    assert_eq!(back(Marker), "null");
    assert_eq!(back(Celsius(21.5)), r#"{"0":21.5}"#);
    assert_eq!(back(Pair(1u8, 2u8)), r#"{"0":1,"1":2}"#);
}

#[test]
fn derived_enums_pick_a_variant_then_give_its_body() {
    let Ui::Enum { name, variants } = Shape::interface() else { panic!() };
    assert_eq!(name, "Shape");
    let names: Vec<&str> = variants.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Dot", "Circle", "Line", "Rect", "Group"]);
    assert_eq!(variants[0].1, Ui::Unit);
    assert_eq!(variants[1].1, f64::interface(), "one unnamed field is the body itself");
    assert_eq!(variants[2].1, Ui::Tuple(vec![i32::interface(), i32::interface()]));
    assert!(matches!(&variants[3].1, Ui::Struct { name, fields } if name.is_empty() && fields.len() == 2));
    assert_eq!(back(Shape::Dot), r#""Dot""#);
    assert_eq!(back(Shape::Circle(1.5)), r#"{"Circle":1.5}"#);
    assert_eq!(back(Shape::Line(1, -2)), r#"{"Line":[1,-2]}"#);
    assert_eq!(back(Shape::Rect { w: 3, h: 4 }), r#"{"Rect":{"w":3,"h":4}}"#);
    assert_eq!(
        back(Shape::Group(vec![Item { name: "a".into(), qty: 1 }])),
        r#"{"Group":[{"name":"a","qty":1}]}"#
    );
    assert_eq!(refused::<Shape>(r#""Square""#), "Shape has no variant Square (it has Dot, Circle, Line, Rect, Group)");
    assert_eq!(refused::<Shape>(r#"{"Rect":{"w":3,"h":400}}"#), "Rect.h: 400 is not a u8 (0 ..= 255)");
    assert_eq!(refused::<Shape>(r#"{"Line":[1]}"#), "Line: expected a list of 2, got a list");
    assert_eq!(refused::<Shape>("3"), "expected a variant of Shape (\"Name\" or {\"Name\": …}), got a number");
}

#[cfg(feature = "num")]
#[test]
fn exact_numbers_are_never_rounded() {
    use num_rational::{BigRational, Ratio};
    assert_eq!(back(Ratio::new(1i32, 3)), "\"1/3\"");
    assert_eq!(back(Ratio::new(6i64, 3)), "\"2\"");
    assert_eq!(Ratio::<i32>::from_json(&Json::str("2.5")).unwrap(), Ratio::new(5, 2));
    assert_eq!(Ratio::<i32>::from_json(&Json::parse("-7").unwrap()).unwrap(), Ratio::new(-7, 1));
    assert_eq!(refused::<Ratio<i32>>("\"1/0\""), "the denominator is 0");
    assert_eq!(refused::<Ratio<i32>>("\"1/4294967296\""), "1/4294967296 does not fit a Ratio<i32>");
    let big: BigRational = Interface::from_json(&Json::str("1/340282366920938463463374607431768211456")).unwrap();
    assert_eq!(back(big), "\"1/340282366920938463463374607431768211456\"");
    assert_eq!(Ratio::<i64>::interface(), Ui::Ratio { ty: "Ratio<i64>".into() });
}

#[test]
fn json_reads_what_it_must_and_refuses_the_rest() {
    assert_eq!(Json::parse(" [1, {\"a\": null}, \"x\\u0041\"] ").unwrap().to_string(), r#"[1,{"a":null},"xA"]"#);
    assert!(Json::parse("[1,]").is_err());
    assert!(Json::parse("{\"a\":1} x").is_err());
    assert!(Json::parse(&"[".repeat(100_000)).is_err(), "deep nesting is refused, not a stack overflow");
    assert_eq!(Json::Str("\u{1}".into()).to_string(), "\"\\u0001\"");
}

#[derive(Interface, Debug, PartialEq)]
struct Tree {
    label: String,
    kids: Vec<Tree>,
}

#[derive(Interface, Debug, PartialEq)]
enum Expr {
    Add(Box<Expr>, Box<Expr>),
    Num(i32),
}

#[test]
fn a_type_that_holds_itself_has_an_editor_that_ends() {
    assert_eq!(
        Tree::interface(),
        Ui::Struct {
            name: "Tree".into(),
            fields: vec![("label".into(), String::interface()), ("kids".into(), Ui::list(Ui::Ref("Tree".into())))],
        }
    );
    // (and again: nothing is left behind by the first time)
    assert_eq!(Tree::interface(), Tree::interface());
    let t = Tree { label: "a".into(), kids: vec![Tree { label: "b".into(), kids: vec![] }] };
    assert_eq!(back(t), r#"{"label":"a","kids":[{"label":"b","kids":[]}]}"#);
    let Ui::Enum { variants, .. } = Expr::interface() else { panic!() };
    assert_eq!(variants[0].1, Ui::Tuple(vec![Ui::Ref("Expr".into()), Ui::Ref("Expr".into())]));
    assert_eq!(
        back(Expr::Add(Box::new(Expr::Num(1)), Box::new(Expr::Num(2)))),
        r#"{"Add":[{"Num":1},{"Num":2}]}"#
    );
    assert_eq!(refused::<Tree>(r#"{"label":"a","kids":[{"label":1,"kids":[]}]}"#), "kids[0].label: expected a text, got a number");
}

#[test]
fn results() {
    assert_eq!(back(Ok::<u8, String>(3)), r#"{"Ok":3}"#);
    assert_eq!(back(Err::<u8, String>("no".into())), r#"{"Err":"no"}"#);
}

#[test]
fn a_text_borrowed_or_owned_is_a_text() {
    // what generated code keeps a text output as (`Cow<'static, str>`)
    use std::borrow::Cow;
    assert_eq!(<Cow<'static, str>>::interface(), String::interface());
    let known: Cow<'static, str> = Cow::Borrowed("warn");
    assert_eq!(known.to_json(), String::from("warn").to_json());
    assert_eq!(<Cow<'static, str>>::from_json(&known.to_json()).unwrap(), "warn");
}
