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
        export texty;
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
    assert_eq!(s.shout(), "A,BB,CCC");
    assert_eq!(s.label(), "A,BB,CCC has  -7");
    assert_eq!(s.half(), -4);
    assert_eq!(s.up(), -3);
    assert_eq!(s.count(), 3);
    g.set_n(7);
    let s = g.settle();
    assert_eq!(s.half(), 3);
    assert_eq!(s.up(), 4);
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
        export walk;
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
    assert_eq!(s.total() as i64, 10);
}

// `sorted` of a list of a known length whose members arrive: sorted as the program runs, as
// long as the list (the written `insert` was E-NO-FIELD on three members), and `sum` of three
// `Int8`s in `-384..=381`
mod three {
    graph::graph! {
        three: {
            a: Int8, b: Int8, c: Int8,
            order: [a, b, c].sorted,
            low:   order[0],
            high:  order[2],
            total: Int16 & [a, b, c].sum,
        };
        export three;
    }
}

#[test]
fn sorted_of_members_that_arrive_runs() {
    use three::*;
    let mut g = Three::new(ThreeInputs { a: 5, b: -7, c: 2 });
    let s = g.settle();
    assert_eq!(s.low(), -7);
    assert_eq!(s.high(), 5);
    assert_eq!(s.total(), 0);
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
        export tri;
    }
}

#[test]
fn struct_combining_with_itself_runs() {
    use tri::*;
    let mut g = Tri::new(TriInputs { n: 4 });
    assert_eq!(g.settle().unwrap().value() as i64, 10);
    g.set_n(100);
    assert_eq!(g.settle().unwrap().value() as i64, 5050);
}

// ---------------------------------------------------------------- regexes on texts that arrive

mod words {
    graph::graph! {
        words: {
            t:     Str,
            ok:    t is r"[a-z]+",
            kind:  match t {
                r"[0-9]+" => "digits",
                r"[a-z]+" => "letters",
                _         => "other",
            },
            first: match t {
                r"(?s)a.*"    => 1,
                r"(?s)[^a].*" => 2,
                ""            => 3,
            },
        };
        export words;
    }
}

#[test]
fn regex_on_a_text_from_rust() {
    use words::*;
    let mut g = Words::new(WordsInputs { t: "hello".into() });
    {
        let s = g.settle();
        assert!(s.ok());
        assert_eq!(s.kind(), "letters");
        assert_eq!(s.first() as i64, 2);
    }
    for (t, ok, kind, first) in [
        ("123", false, "digits", 2),
        ("Hello", false, "other", 2),
        ("abc", true, "letters", 1),
        ("", false, "other", 3),
        ("a\nb", false, "other", 1),
    ] {
        g.set_t(t.to_string());
        let s = g.settle();
        assert_eq!(s.ok(), ok, "{t:?}");
        assert_eq!(s.kind(), kind, "{t:?}");
        assert_eq!(s.first() as i64, first, "{t:?}");
    }
}

// ---------------------------------------------------------------- a set made from a list from Rust

mod seen {
    graph::graph! {
        seen: {
            names: [Str; _],
            // a field written `users: in names` would hold one member of the set (a field
            // holds a value, OPEN_QUESTIONS 1), so the set is written where it is used
            count: (in names).len,
            ann:   "ann" is in names,
            loud:  [u.upper for u in (in names).members],
        };
        export seen;
    }
}

#[test]
fn a_set_made_from_a_list_from_rust() {
    use graph::graph_std::VecList;
    use seen::*;
    let mut g = Seen::new(SeenInputs {
        names: VecList::from(vec!["ann".to_string(), "bo".into(), "ann".into(), "cy".into()]),
    });
    let s = g.settle();
    assert_eq!(s.count() as i64, 3);
    assert!(s.ann());
    let loud: Vec<String> = s.loud().iter().cloned().collect();
    assert_eq!(loud, ["ANN", "BO", "CY"]);
}

// ---------------------------------------------------------------- a map whose names arrive

mod rates {
    graph::graph! {
        conv: {
            line:  Str,
            key:   Str,
            words: (split & { text: line, by: " " }).parts,
            rates: { [w, w.len] for w in words },
            usd:   match rates { NotUnique => 0, m => match (get & { from: m, at: "usd" }).value { Missing => 0, x => x } },
            some:  match rates { NotUnique => 0, m => match (get & { from: m, at: key }).value { Missing => 0, x => x } },
            n:     match rates { NotUnique => 0, m => m.len },
            km:    match rates { NotUnique => 0, m => match ({ km: 2 } & m) { NotUnique => 99, u => u.km } },
            clash: match rates { NotUnique => 0, m => match ({ usd: 9 } & m) { NotUnique => 99, u => u.usd } },
            both:  match rates {
                r & Pair  => r.usd + r.eur,
                NotUnique => 0,
                _         => 1,
            },
        };
        Pair: { usd: UInt8, eur: UInt8 };
        export conv;
    }
}

#[test]
fn a_map_whose_names_arrive_while_the_program_runs() {
    use rates::*;
    let mut g = Conv::new(ConvInputs { line: "usd eur yen eur".into(), key: "yen".into() });
    {
        let s = g.settle();
        assert_eq!(s.usd() as i64, 3);
        assert_eq!(s.some() as i64, 3);
        assert_eq!(s.n() as i64, 3); // "eur" twice with one value: one name
        assert_eq!(s.km() as i64, 2); // `km` is a known field, not stored
    }
    g.set_key("nope".to_string());
    assert_eq!(g.settle().some() as i64, 0); // Missing
    g.set_line("km usd".to_string());
    let s = g.settle();
    assert_eq!(s.km() as i64, 2); // "km" arrives with 2: the same value
    assert_eq!(s.clash() as i64, 99); // "usd" arrives with 3, the known field says 9
    assert_eq!(s.both() as i64, 1); // no `eur`: not a `Pair`
    g.set_line("eur".to_string());
    let s = g.settle();
    assert_eq!(s.clash() as i64, 9);
    g.set_line("usd eur".to_string());
    assert_eq!(g.settle().both() as i64, 6); // a `Pair`: 3 + 3
}

// ---------------------------------------------------------------- the book's `incoming` / `rates`

mod incoming {
    graph::graph! {
        conv: {
            incoming: [[Str, Int32]; _],     // given by Rust
            rates:    { [k, v] for [k, v] in incoming },  // a map, or NotUnique
            usd:      match rates {
                NotUnique => -1,
                m         => match (get & { from: m, at: "usd" }).value { Missing => 0, x => x },
            },
        };
        export conv;
    }
}

#[test]
fn incoming_pairs_from_rust_make_a_map() {
    use graph::graph_std::VecList;
    use incoming::*;
    let mut g = Conv::new(ConvInputs {
        incoming: VecList::from(vec![("usd".to_string(), 3), ("eur".into(), 4)]),
    });
    assert_eq!(g.settle().usd(), 3);
    g.set_incoming(VecList::from(vec![("eur".to_string(), 4)]));
    assert_eq!(g.settle().usd(), 0);
    g.set_incoming(VecList::from(vec![("usd".to_string(), 1), ("usd".into(), 2)]));
    assert_eq!(g.settle().usd(), -1);
    g.set_incoming(VecList::from(vec![("usd".to_string(), 5), ("usd".into(), 5)]));
    assert_eq!(g.settle().usd(), 5);
}

// ---------------------------------------------------------------- more than one `in` part at run time

mod flat {
    graph::graph! {
        flat: {
            t:     Str,
            lines: (split & { text: t, by: ";" }).parts,
            words: [w.upper for l in lines, w in (split & { text: l, by: " " }).parts, w.len > 1: true],
            count: words.len,
        };
        export flat;
    }
}

#[test]
fn for_with_several_in_parts_over_lists_from_rust() {
    use flat::*;
    let mut g = Flat::new(FlatInputs { t: "ab c;de fg h".into() });
    let s = g.settle();
    let words: Vec<String> = s.words().iter().cloned().collect();
    assert_eq!(words, ["AB", "DE", "FG"]);
    assert_eq!(s.count() as i64, 3);
}

// ---------------------------------------------------------------- a quotient by a divisor from Rust

mod quotient {
    graph::graph! {
        q: { a: Int32, b: Int32 & > 0, f: (a / b).floor, c: (a / b).ceil, x: (a / b).float };
        export q;
    }
}

#[test]
fn floor_ceil_and_float_of_a_quotient_by_a_run_time_divisor() {
    use quotient::*;
    let mut g = Q::new(QInputs { a: -7, b: 2 }).unwrap();
    {
        let s = g.settle();
        assert_eq!((s.f() as i64, s.c() as i64, s.x()), (-4, -3, -3.5));
    }
    g.set_a(7);
    let s = g.settle();
    assert_eq!((s.f() as i64, s.c() as i64, s.x()), (3, 4, 3.5));
}
