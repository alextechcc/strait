//! The library's `OrderedMap` (book, The library: "Values by key, in order") in the Rust
//! `graph!` writes, with pairs that arrive while the program runs, and the same answers as
//! the evaluator gives for the same pairs known when compiling. The hand-written target is
//! `crates/graph-codegen/tests/targets/ordered_map.rs`.

use crate::book_support as book_support;
use book_support::*;

const TILL: &str = r#"
    items: [[Str, Int32]; _];
    item:  Str;
    menu:  OrderedMap: { pairs: items };
    till: {
        names: menu.keys,
        count: menu.values.len,
        first: match menu.values { [v, .._] => v, [] => 0 },
        price: match menu.at {
            NotUnique => -2,
            found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
        },
    };
    till.build.visible: true;
"#;

mod till {
    graph::graph! {
        items: [[Str, Int32]; _];
        item:  Str;
        menu:  OrderedMap: { pairs: items };
        till: {
            names: menu.keys,
            count: menu.values.len,
            first: match menu.values { [v, .._] => v, [] => 0 },
            price: match menu.at {
                NotUnique => -2,
                found     => match (get: { from: found, at: item }).value { Missing => -1, c => c },
            },
        };
        till.build.visible: true;
    }
}

/// The same struct with the pairs and the key known, worked out by the evaluator.
fn evaluated(pairs: &[(&str, i32)], item: &str, field: &str) -> String {
    let written: Vec<String> = pairs.iter().map(|(k, v)| format!("[{k:?}, {v}]")).collect();
    let src = TILL
        .replace("items: [[Str, Int32]; _];", &format!("items: [{}];", written.join(", ")))
        .replace("item:  Str;", &format!("item: {item:?};"))
        .replace("export till:", "till:");
    value(&src, &format!("till.{field}"))
}

#[test]
fn the_evaluator_and_rust_agree() {
    use graph::graph_std::VecList;
    use till::*;
    let cases: &[&[(&str, i32)]] = &[
        &[("tea", 3), ("milk", 2), ("bun", 5)],
        &[("bun", 5), ("tea", 3), ("milk", 2)],
        &[("jam", 4), ("tea", 3), ("jam", 4)],
        &[("jam", 4), ("jam", 1)],
        &[("tea", 3)],
    ];
    for pairs in cases {
        for item in ["tea", "jam", "milk"] {
            let g = Till::new(TillInputs {
                menu_pairs: VecList::from(pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect::<Vec<_>>()),
                item: item.into(),
            });
            let names: Vec<String> = g.names().as_slice().iter().map(|k| format!("{k:?}")).collect();
            assert_eq!(format!("[{}]", names.join(", ")), evaluated(pairs, item, "names"), "{pairs:?}");
            assert_eq!(g.count().to_string(), evaluated(pairs, item, "count"), "{pairs:?}");
            assert_eq!(g.first().to_string(), evaluated(pairs, item, "first"), "{pairs:?}");
            assert_eq!(g.price().to_string(), evaluated(pairs, item, "price"), "{pairs:?} {item}");
        }
    }
    // no pairs: nothing added first, every key `Missing`
    let g = Till::new(TillInputs { menu_pairs: VecList::from(Vec::new()), item: "tea".into() });
    assert_eq!((g.count(), g.first(), g.price()), (0, 0, -1));
}

#[test]
fn changing_the_pairs_forgets_what_reads_them() {
    use graph::graph_std::VecList;
    use till::*;
    let mut g = Till::new(TillInputs {
        menu_pairs: VecList::from(vec![("tea".to_string(), 3), ("milk".into(), 2)]),
        item: "milk".into(),
    });
    assert_eq!(g.price(), 2);
    g.set_item("tea".to_string());
    assert_eq!(g.price(), 3);
    g.set_menu_pairs(VecList::from(vec![("tea".to_string(), 3), ("tea".into(), 4)]));
    assert_eq!(g.price(), -2);
    assert_eq!(g.names().as_slice(), ["tea", "tea"]);
}
