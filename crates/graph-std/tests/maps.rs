//! Maps and sets held as data (book, section 10).

use graph_std::tag::{self, NotUnique};
use graph_std::{copy_map, FromKnown, Got, HashMapStore, HashSetStore, Known, MapStore, Str, StrView};

type Rates = HashMapStore<Str, f64>;

fn s(x: &str) -> Str {
    Str::from(x)
}

#[test]
fn map_from_pairs_without_conflict() {
    // rates: { [k, v] for [k, v] in incoming };
    let incoming = vec![(s("eur"), 1.0), (s("usd"), 1.1), (s("gbp"), 0.85)];
    let rates = Rates::from_pairs(incoming).unwrap();
    assert_eq!(rates.len(), 3);
    assert_eq!(rates.get(&s("usd")), Got::Value(1.1));
    assert_eq!(rates.get(&s("yen")), Got::Missing);
    assert_eq!(rates.get(&s("yen")).missing(), Some(tag::Missing));
}

#[test]
fn map_same_name_same_value_is_one_field() {
    let rates = Rates::from_pairs([(s("eur"), 1.0), (s("eur"), 1.0)]).unwrap();
    assert_eq!(rates.len(), 1);
    assert_eq!(rates.get(&s("eur")), Got::Value(1.0));
}

#[test]
fn map_name_with_two_values_is_not_unique() {
    let rates = Rates::from_pairs([(s("eur"), 1.0), (s("usd"), 1.1), (s("eur"), 2.0)]);
    assert_eq!(rates.err(), Some(NotUnique));
}

#[test]
fn map_values_are_looked_at_through_their_own_store() {
    // A map whose values are texts: `get` gives a look at the text, not a copy.
    let names = HashMapStore::<i32, Str>::from_pairs([(1, s("one")), (2, s("two"))]).unwrap();
    let Got::Value(one) = names.get(&1) else { panic!() };
    assert_eq!(one, StrView("one"));
}

#[test]
fn set_held_as_data() {
    // names: ["ann", "bo", "ann"]; seen: { [name, None] for name in names };
    let names = ["ann", "bo", "ann"];
    let seen: HashSetStore<Str> = HashSetStore::from_pairs(names.iter().map(|n| (s(n), tag::None))).unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen.get(&s("ann")), Got::Value(tag::None));
    assert_eq!(seen.get(&s("cy")), Got::Missing);
    assert!(seen.contains(&s("bo")));
}

#[allow(non_camel_case_types)]
struct __known_prices;
impl Known for __known_prices {
    type Data = &'static [(Str, u32)];
    // sorted by name, each name once: the compiler writes it so
    const DATA: &'static [(Str, u32)] =
        &[(Str::from_static("apple"), 3), (Str::from_static("pear"), 2)];
}

#[allow(non_camel_case_types)]
struct __known_vowels;
impl Known for __known_vowels {
    type Data = &'static [char];
    const DATA: &'static [char] = &['a', 'e', 'i', 'o', 'u'];
}

#[test]
fn known_map_and_set_in_const() {
    let prices = const { <HashMapStore<Str, u32> as FromKnown<__known_prices>>::VALUE };
    assert!(prices.is_static() && prices.is_well_formed());
    assert_eq!(prices.get(&s("pear")), Got::Value(2));
    assert_eq!(prices.get(&s("plum")), Got::Missing);
    assert_eq!(prices.len(), 2);

    let vowels = const { <HashSetStore<char> as FromKnown<__known_vowels>>::VALUE };
    assert!(vowels.is_well_formed());
    assert_eq!(vowels.get(&'e'), Got::Value(tag::None));
    assert_eq!(vowels.get(&'x'), Got::Missing);
}

#[test]
fn copy_between_map_stores() {
    let prices = const { <HashMapStore<Str, u32> as FromKnown<__known_prices>>::VALUE };
    let owned: HashMapStore<Str, u32> = copy_map(&prices);
    assert!(!owned.is_static());
    assert_eq!(owned.get(&s("apple")), Got::Value(3));
    assert_eq!(owned.len(), 2);
    let mut pairs: Vec<(String, u32)> =
        owned.pairs().map(|(k, v)| (k.as_str().to_owned(), v)).collect();
    pairs.sort();
    assert_eq!(pairs, [("apple".to_owned(), 3), ("pear".to_owned(), 2)]);
}
