//! Lists, structs that combine with themselves and the library's fields, on values that
//! arrive while the program runs (book sections 6 to 10), on the new pipeline
//! (`graph!`): what the evaluator leaves for run time is run by Rust.

// ---------------------------------------------------------------- the library's fields

mod texty {
    graph::graph! {
        texty: {
            line:  Str,
            n:     Int32,
            shout: line.trim.upper,
            label: (format & { text: "{} has {:>3}", with: [shout, n] }).value,
            half:  (n / 2).floor,
            up:    (n / 2).ceil,
            parts: (split & { text: line, by: "," }).parts,
            count: parts.len,
        };
    }
}

#[test]
fn library_fields_of_values_not_known_run() {
    use texty::*;
    let mut g = Texty::new(TextyInputs {
        line: " a,bb,ccc ".into(),
        n: -7,
    });
    let s = g.settle();
    assert_eq!(s.shout().as_str(), "A,BB,CCC");
    assert_eq!(s.label().as_str(), "A,BB,CCC has  -7");
    assert_eq!(*s.half(), -4);
    assert_eq!(*s.up(), -3);
    assert_eq!(*s.count(), 3);
    g.set_n(7);
    let s = g.settle();
    assert_eq!(*s.half(), 3);
    assert_eq!(*s.up(), 4);
}

// ---------------------------------------------------------------- for on a list not known

mod walk {
    graph::graph! {
        walk: {
            line:  Str,
            parts: (split & { text: line, by: " " }).parts,
            loud:  [p.upper for p in parts],
            long:  [p for p in parts, p.len > 2: true],
            sizes: [p.len for p in parts],
            order: sizes.sorted,
            total: sizes.sum,
        };
    }
}

#[test]
fn for_on_a_list_not_known_runs() {
    use walk::*;
    let mut g = Walk::new(WalkInputs {
        line: "a bbb cc dddd".into(),
    });
    let s = g.settle();
    let loud: Vec<String> = s.loud().iter().cloned().collect();
    assert_eq!(loud, ["A", "BBB", "CC", "DDDD"]);
    let long: Vec<String> = s.long().iter().cloned().collect();
    assert_eq!(long, ["bbb", "dddd"]);
    let sizes: Vec<_> = s.sizes().iter().map(|x| *x as i64).collect();
    assert_eq!(sizes, [1, 3, 2, 4]);
    let order: Vec<_> = s.order().iter().map(|x| *x as i64).collect();
    assert_eq!(order, [1, 2, 3, 4]);
    assert_eq!(*s.total() as i64, 10);
}

// ---------------------------------------------------------------- a struct that combines with itself

mod tri {
    graph::graph! {
        tri: { n: UInt8, value: UInt16 & match n {
            0       => 0,
            m & > 0 => match m + (tri & { n: m - 1 }).value {
                s & UInt16 => s,
                _          => 0,
            },
        } };
    }
}

#[test]
fn struct_combining_with_itself_runs() {
    use tri::*;
    let mut g = Tri::new(TriInputs { n: 4 }).unwrap();
    assert_eq!(*g.settle().unwrap().value() as i64, 10);
    g.set_n(100);
    assert_eq!(*g.settle().unwrap().value() as i64, 5050);
}
